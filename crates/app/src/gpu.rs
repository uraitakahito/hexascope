//! 空間の点を GPU で描く描き手（wasm の時だけ）。eframe の wgpu（WebGPU。無ければ WebGL2）に、egui の paint callback で描く。
//!
//! - 1 点 = 1 instance（位置・半径・塗りの色）。4 つの頂点の四角を、fragment shader で円に切る。
//! - 点を GPU に送るのは、点が替わった時（答えか割り当てか絞りが替わった後の初めの枚。[`Scene::fresh`]）だけ。絞りに合わない
//!   点は送らない。毎枚は、目の行列などの
//!   小さな uniform だけを送る。
//! - 時の窓の内外も、点を送り直さずに決める: 点ごとに時刻（期間の初めからの秒）を持たせ、窓の始めと終わり（同じ物差し）と
//!   灰の色を uniform で送り、窓の外の点は、vertex shader で塗りを灰にし、塗りと縁を [`OUTSIDE_FADE`] の濃さにする
//!   （Painter の道と同じ決まり）。窓が無い時は、uniform の印（`window.z` が 0）で、みな内として描く。
//!   窓の外の点は深さを書かず（1 度目で捨てる）、窓の内の点の後に描く（3 度目）。だから灰の点は、手前に在れば奥の点の上に
//!   薄く重なり（奥の点を隠さない。Painter と同じ）、奥に在れば、手前の窓の内の点の深さで隠れる。灰の点どうしの重なりは、
//!   描く順に依る（どれも薄いので、見分けにくい）。
//!   秒は f32 なので、1 年の期間の終わりの近くで 2 秒ほどの細かさ。窓の端から 1 秒ほどの内の点は、CPU（ミリ秒）と内外が違いうる。
//! - 写しは芯の [`usagescope_core::Eye::matrix`] の行列をそのまま使う（WGSL では `vec4(p, 1.0) * m`）ので、CPU の写し
//!   （[`usagescope_core::project`]。指の下の点の選び・枠・字）と同じ所に点が写る。半径も [`usagescope_core::Eye::apparent`]
//!   と同じ遠近の決まり。
//! - 重なりは深さの buffer（[`DEPTH_BITS`]）で決める。描きは 3 度: 1 度目は、窓の内の点の塗りの芯（覆いが 1 の所）だけの深さを
//!   書き、色は書かない。2 度目は窓の内の点、3 度目は窓の外の点を、深さを書かずに比べて（同じか手前なら通す）、色を重ねる。半透明の縁と端を滑らかにする画素は
//!   深さを書かないので、重なった点の見え方は、点を描く順に依らない（手前の点の芯の下の、奥の点だけが隠れる）。
//!   見た目（塗りの濃さ・白の縁）は Painter と同じ。違いは 1 つ: 手前の点の塗り（88%）の下の奥の点は、Painter では 12% 透けて
//!   見えるが、GPU では隠れる。
use std::sync::Arc;

use eframe::egui_wgpu::{self, wgpu};
use usagescope_core::Matrix;
use usagescope_core::space::NEAR;

use crate::space::{Dots, EDGE, Renderer, Scene};
use crate::theme::{OUTSIDE, OUTSIDE_FADE};

/// 深さの buffer の bit の数（eframe の `WebOptions::depth_buffer` と、点の pipeline の深さの形）。
pub(crate) const DEPTH_BITS: u8 = 24;

/// 点 1 つ（instance 1 つ）。
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    /// 箱の中の位置。
    at: [f32; 3],
    /// 目の距離の所での半径（画面の点の単位）。
    radius: f32,
    /// 塗りの色（egui の色。premultiplied の gamma の値）。
    fill: [u8; 4],
    /// 時刻（期間の初めからの秒）。
    t: f32,
}

/// 毎枚送る値。
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    /// 芯の目の行列（行ごと）。
    matrix: Matrix,
    /// 描く枠の幅と高さ（画面の点の単位）・画面の点あたりの画素の数・目の距離。
    frame: [f32; 4],
    /// 縁の色（premultiplied。0〜1）。
    edge: [f32; 4],
    /// 写す深さの手前の限り（芯の `NEAR`）・縁の太さ（画面の点の単位）・使わない・使わない。
    misc: [f32; 4],
    /// 時の窓の始めと終わり（期間の初めからの秒）・窓が在れば 1（無ければ 0。始めと終わりは見ない）・窓の外の点の濃さ。
    window: [f32; 4],
    /// 窓の外の点の塗りの色（0〜1。不透明）。
    outside: [f32; 4],
}

// uniform は 16 byte ごとに並ぶ（WGSL の vec4 と mat4x4 の並び）。
const _: () = assert!(size_of::<Uniform>().is_multiple_of(16));

const SHADER: &str = r#"
struct U {
    m: mat4x4<f32>,
    frame: vec4<f32>,
    edge: vec4<f32>,
    misc: vec4<f32>,
    window: vec4<f32>,
    outside: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;

struct Out {
    @builtin(position) pos: vec4<f32>,
    // 円の中心からの位置（画素）。
    @location(0) off: vec2<f32>,
    // 塗りの円の半径（画素）。
    @location(1) r: f32,
    @location(2) fill: vec4<f32>,
    // 塗りと縁に掛ける濃さ（窓の内は 1）。
    @location(3) fade: f32,
};

@vertex
fn vs(@builtin(vertex_index) v: u32, @location(0) at: vec3<f32>, @location(1) radius: f32,
      @location(2) fill: vec4<f32>, @location(3) t: f32) -> Out {
    var corners = array<vec2<f32>, 4>(vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(1.0, 1.0));
    let corner = corners[v];
    // 芯の行列は行ごとの配列なので、列ごとに読む mat4x4 では、左から掛ける（CPU の写しと同じ値）。
    let clip = vec4<f32>(at, 1.0) * u.m;
    // 芯の Eye::apparent と同じ遠近: 半径 × 目の距離 / 深さ（深さは NEAR より手前を NEAR として見る）。
    let ppp = u.frame.z;
    let r = radius * u.frame.w / max(clip.w, u.misc.x) * ppp;
    // 四角は、塗りの円と縁と、縁の端を滑らかにする 1 画素を覆う。
    let reach = r + u.misc.y * ppp + 1.0;
    let shift = corner * reach / ppp * 2.0 / u.frame.xy * clip.w;
    var out: Out;
    out.pos = vec4<f32>(clip.x + shift.x, clip.y + shift.y, clip.z, clip.w);
    out.off = corner * reach;
    out.r = r;
    // 窓の外（窓が在り、[始め, 終わり) の外）の点は、灰で薄く描く。
    let outside = u.window.z > 0.5 && (t < u.window.x || t >= u.window.y);
    out.fill = select(fill, u.outside, outside);
    out.fade = select(1.0, u.window.w, outside);
    return out;
}

// Painter の円と同じ見た目: 半径までを塗り、その外に太さ misc.y の縁（塗りの外側）。端は 1 画素で滑らかにする。
fn shade(i: Out) -> vec4<f32> {
    let d = length(i.off);
    let width = u.misc.y * u.frame.z;
    let cover = clamp(i.r + width + 0.5 - d, 0.0, 1.0);
    if (cover <= 0.0) {
        discard;
    }
    let rim = clamp(d - i.r + 0.5, 0.0, 1.0);
    return mix(i.fill, u.edge, rim) * cover * i.fade;
}

// 1 度目（深さだけ）: 塗りの芯（覆いが 1 で、縁の混ざらない所）だけを残す。色は書かない（pipeline の write_mask が空）。
// 窓の外の点（fade が 1 より小さい）は深さを書かない: 薄い灰の点が、奥の窓の内の点を消さない（Painter と同じく透けて見える）。
@fragment
fn fs_depth(i: Out) -> @location(0) vec4<f32> {
    if (i.fade < 1.0 || length(i.off) > i.r - 0.5) {
        discard;
    }
    return vec4<f32>(0.0);
}

// 2 度目は窓の内の点だけ、3 度目は窓の外の点（fade が 1 より小さい）だけを描く。
fn only(i: Out, outside: bool) {
    if ((i.fade < 1.0) != outside) {
        discard;
    }
}

// 描く先が gamma の形（eframe が選ぶ Rgba8Unorm・Bgra8Unorm）の時。egui の色をそのまま出す。
@fragment
fn fs_gamma(i: Out) -> @location(0) vec4<f32> {
    only(i, false);
    return shade(i);
}

@fragment
fn fs_gamma_outside(i: Out) -> @location(0) vec4<f32> {
    only(i, true);
    return shade(i);
}

fn linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c < vec3<f32>(0.04045));
}

// 描く先が sRGB の形の時（GPU が gamma に戻す）。premultiplied のまま、色を linear にして出す。
fn to_linear(c: vec4<f32>) -> vec4<f32> {
    if (c.a <= 0.0) {
        return c;
    }
    return vec4<f32>(linear(c.rgb / c.a) * c.a, c.a);
}

@fragment
fn fs_linear(i: Out) -> @location(0) vec4<f32> {
    only(i, false);
    return to_linear(shade(i));
}

@fragment
fn fs_linear_outside(i: Out) -> @location(0) vec4<f32> {
    only(i, true);
    return to_linear(shade(i));
}
"#;

/// GPU に置く物（eframe の描き手の `callback_resources` に置き、callback が引く）。
struct Resources {
    /// 1 度目（窓の内の点の芯の深さだけ）・2 度目（窓の内の点の色）・3 度目（窓の外の点の色）。
    depth: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    outside: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    instances: wgpu::Buffer,
    /// `instances` に入る点の数。
    capacity: usize,
    /// GPU に在る点の数と、その版（[`Gpu::version`] と同じなら、送り直さない）。
    count: u32,
    version: u64,
}

/// 初めに取る、点の buffer の大きさ（点の数）。足りなければ、2 の冪で取り直す。
const FIRST_CAPACITY: usize = 1024;

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("usagescope の点"),
        size: (capacity * size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// GPU の描き手。点の値（CPU の側）を持ち、替わるたびに版を進める。GPU に送るのは、版が替わった枚の callback だけ
/// （egui が枚を捨てて描き直しても、点は描き手に残るので、次の枚で送る）。
#[derive(Debug)]
pub(crate) struct Gpu {
    points: Arc<Vec<Instance>>,
    version: u64,
}

impl Gpu {
    /// eframe の wgpu の描き手（`CreationContext::wgpu_render_state`）に、点の pipeline と buffer を作って置く。
    pub(crate) fn new(state: &egui_wgpu::RenderState) -> Self {
        let device = &state.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("usagescope の点"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("usagescope の点"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("usagescope の点"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Unorm8x4, 3 => Float32];
        let (fragment, fragment_outside) = if state.target_format.is_srgb() {
            ("fs_linear", "fs_linear_outside")
        } else {
            ("fs_gamma", "fs_gamma_outside")
        };
        // 点の pipeline。`entry` は fragment の入口、`write_depth` は深さを書くか、`colors` は色を書くか。
        let make = |label: &str, entry: &str, write_depth: bool, colors: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Instance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: state.target_format,
                        // egui と同じ premultiplied の重ね方。
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: if colors {
                            wgpu::ColorWrites::ALL
                        } else {
                            wgpu::ColorWrites::empty()
                        },
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                // 深さの buffer は eframe が持つ（WebOptions の depth_buffer。毎枚、消してから egui を描く）。
                // 1 度目は芯の深さを書き（手前の点が勝つ）、2 度目は書かずに比べる（自分の芯と同じ深さも通す）。
                depth_stencil: egui_wgpu::depth_format_from_bits(DEPTH_BITS, 0).map(|format| {
                    wgpu::DepthStencilState {
                        format,
                        depth_write_enabled: Some(write_depth),
                        depth_compare: Some(if write_depth {
                            wgpu::CompareFunction::Less
                        } else {
                            wgpu::CompareFunction::LessEqual
                        }),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let depth = make("usagescope の点の深さ", "fs_depth", true, false);
        let pipeline = make("usagescope の点", fragment, false, true);
        let outside = make("usagescope の窓の外の点", fragment_outside, false, true);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("usagescope の目"),
            size: size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("usagescope の目"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        state.renderer.write().callback_resources.insert(Resources {
            depth,
            pipeline,
            outside,
            uniform,
            bind,
            instances: instance_buffer(device, FIRST_CAPACITY),
            capacity: FIRST_CAPACITY,
            count: 0,
            version: 0,
        });
        Self {
            points: Arc::default(),
            version: 0,
        }
    }

    /// 点の値を、instance の並びにする（絞りに合う点だけ）。
    fn instances(dots: &Dots) -> Vec<Instance> {
        dots.at
            .iter()
            .zip(&dots.radius)
            .zip(&dots.fill)
            .zip(&dots.t)
            .zip(&dots.shown)
            // 絞りに合わない点は送らない（絞りが替わると、点を作り直して送り直す）。
            .filter(|(_, shown)| **shown)
            .map(|((((at, radius), fill), t), _)| Instance {
                at: *at,
                radius: *radius,
                fill: fill.to_array(),
                t: *t,
            })
            .collect()
    }
}

impl Renderer for Gpu {
    fn draw(&mut self, painter: &egui::Painter, scene: Scene<'_>) {
        if let Some(dots) = scene.fresh {
            self.points = Arc::new(Self::instances(dots));
            self.version += 1;
        }
        let edge = EDGE.to_normalized_gamma_f32();
        let uniform = Uniform {
            matrix: scene.matrix,
            frame: [
                scene.rect.width(),
                scene.rect.height(),
                painter.ctx().pixels_per_point(),
                scene.distance,
            ],
            edge,
            misc: [NEAR, 1.0, 0.0, 0.0],
            window: match scene.window {
                Some([from, to]) => [from, to, 1.0, OUTSIDE_FADE],
                None => [0.0, 0.0, 0.0, OUTSIDE_FADE],
            },
            outside: OUTSIDE.to_normalized_gamma_f32(),
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(
            scene.rect,
            Draw {
                uniform,
                points: Arc::clone(&self.points),
                version: self.version,
            },
        ));
    }
}

/// 1 枚の点の描き（egui の paint callback）。
struct Draw {
    uniform: Uniform,
    points: Arc<Vec<Instance>>,
    version: u64,
}

impl egui_wgpu::CallbackTrait for Draw {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(r) = resources.get_mut::<Resources>() else {
            return Vec::new();
        };
        queue.write_buffer(&r.uniform, 0, bytemuck::bytes_of(&self.uniform));
        // 点を送るのは、版が替わった時だけ。
        if r.version != self.version {
            if self.points.len() > r.capacity {
                r.capacity = self.points.len().next_power_of_two();
                r.instances = instance_buffer(device, r.capacity);
            }
            if !self.points.is_empty() {
                queue.write_buffer(&r.instances, 0, bytemuck::cast_slice(&self.points));
            }
            r.count = u32::try_from(self.points.len()).unwrap_or(u32::MAX);
            r.version = self.version;
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(r) = resources.get::<Resources>() else {
            return;
        };
        if r.count == 0 {
            return;
        }
        pass.set_bind_group(0, &r.bind, &[]);
        pass.set_vertex_buffer(0, r.instances.slice(..));
        // 1 度目: 窓の内の点の芯の深さだけ。2 度目: 窓の内の点の色。3 度目: 窓の外の点の色（深さは、どちらも比べるだけ）。
        for pipeline in [&r.depth, &r.pipeline, &r.outside] {
            pass.set_pipeline(pipeline);
            pass.draw(0..4, 0..r.count);
        }
    }
}
