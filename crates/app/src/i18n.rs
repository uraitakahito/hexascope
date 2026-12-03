//! 画面の字。字は訳の file（`crates/app/locales/<言語>.ftl`。Fluent の書き方）に鍵と一緒に持ち、ここで鍵から引く。
//!
//! - 引くのは [`t`]（差し込みの無い字）と [`t_args`]（差し込みの有る字）。**鍵は、いつも字（`"top-reload"`）で書く**
//!   （変数や `format!` で渡さない）。試験（`tests/locales.rs`）が、コードの `t(`・`t_args(` の鍵を拾い、訳の file の鍵と
//!   比べる（コードが使うのに file に無い鍵・file に在るのにコードが使わない鍵を落とす）。欄の名のように族を成す字も、
//!   族ごとの `match` の腕で字の鍵を引く（[`dim`] など。欄を足すと、`match` の抜けを compile が止める）。
//! - 差し込む値は 2 つに分ける: 数え上げ（行の数・点の数など）は数のまま渡す（Fluent の複数の選びは、数の時だけ効く）。
//!   形を芯が決める値（`12k`・`$0.106`・時刻）は、芯の書き方で字にしてから渡す（言語で形を変えない）。
//! - 引けない鍵と、組み立ての誤り（差し込みの変数の抜けなど）は、試験と手元（`debug_assertions`）では panic する。
//!   本番では鍵の字をそのまま出す（ブラウザの console に 1 度だけ書く）。
//! - 束は、糸ごとに 1 度だけ作る（画面は 1 本の糸で描く。試験は試験ごとの糸）。束を App に持たせて描く関数へ参照で
//!   渡す形にしないのは、描く関数（表・時の帯・空間など）に引数を足さずに済み、Fluent の束の型（Send・Sync でない）にも
//!   縛られないため。その代わり、引いた字を画面の状態に持ち越さない（描くたびに引く。持ち越すと、言語を替えても古い字が
//!   残る）。
use std::cell::RefCell;
use std::collections::HashSet;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use hexascope_core::align::Unaligned;
use hexascope_core::{Dim, NO_NAME, Spacing, View};

/// 日本語の訳の file。
pub const JA: &str = include_str!("../locales/ja.ftl");

thread_local! {
    /// 字を引く束。
    static BUNDLE: FluentBundle<FluentResource> = bundle("ja", JA);
    /// 本番で、引けなかったと書いた鍵（同じ鍵を 2 度書かない）。
    static REPORTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// 言語 `id` の束を、訳の file の字から作る。字は wasm に埋め込んだ物なので、読めなければ作りの誤り（panic）。
fn bundle(id: &str, source: &str) -> FluentBundle<FluentResource> {
    let lang = id.parse().expect("言語の名");
    let mut bundle = FluentBundle::new(vec![lang]);
    // 差し込んだ値の前後に、向きを隔てる印（U+2068・U+2069）を入れない（egui の font に無い字で、四角に描かれうる。
    // 画面の言語は左から右だけなので要らない）。
    bundle.set_use_isolating(false);
    let resource = FluentResource::try_new(source.to_owned())
        .unwrap_or_else(|(_, errors)| panic!("訳の file（{id}）を読めない: {errors:?}"));
    bundle
        .add_resource(resource)
        .unwrap_or_else(|errors| panic!("訳の file（{id}）の鍵が重なる: {errors:?}"));
    bundle
}

/// 鍵 `key` の字（差し込みの無い字）。
pub fn t(key: &str) -> String {
    format(key, None)
}

/// 鍵 `key` の字に、`args`（変数の名と値）を差し込んだ物。数え上げは数のまま渡す（`("rows", rows.into())`）。
pub fn t_args(key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
    let mut fluent = FluentArgs::with_capacity(args.len());
    for (name, value) in args {
        fluent.set(*name, value.clone());
    }
    format(key, Some(&fluent))
}

fn format(key: &str, args: Option<&FluentArgs<'_>>) -> String {
    BUNDLE.with(|bundle| {
        let Some(pattern) = bundle.get_message(key).and_then(|message| message.value()) else {
            return missing(key, "鍵が無い");
        };
        let mut errors = Vec::new();
        let text = bundle
            .format_pattern(pattern, args, &mut errors)
            .into_owned();
        if errors.is_empty() {
            text
        } else {
            missing(key, &format!("{errors:?}"))
        }
    })
}

/// 引けなかった鍵。試験と手元では panic、本番では鍵の字（console に 1 度だけ書く）。
fn missing(key: &str, why: &str) -> String {
    if cfg!(debug_assertions) {
        panic!("訳の字を引けない（{key}）: {why}");
    }
    REPORTED.with(|reported| {
        if reported.borrow_mut().insert(key.to_owned()) {
            #[cfg(target_arch = "wasm32")]
            log::error!("訳の字を引けない（{key}）: {why}");
        }
    });
    key.to_owned()
}

/// 欄の名。
pub fn dim(dim: Dim) -> String {
    match dim {
        Dim::Time => t("dim-time"),
        Dim::Model => t("dim-model"),
        Dim::Role => t("dim-role"),
        Dim::Key => t("dim-key"),
        Dim::Actor => t("dim-actor"),
        Dim::Agent => t("dim-agent"),
        Dim::Cost => t("dim-cost"),
        Dim::CostPerResponse => t("dim-cost-per-response"),
        Dim::InputTokens => t("dim-input-tokens"),
        Dim::OutputTokens => t("dim-output-tokens"),
        Dim::CacheReadTokens => t("dim-cache-read-tokens"),
        Dim::CacheWriteTokens => t("dim-cache-write-tokens"),
        Dim::Turns => t("dim-turns"),
        Dim::MaxContext => t("dim-max-context"),
    }
}

/// 刻み方の名。
pub fn spacing(spacing: Spacing) -> String {
    match spacing {
        Spacing::Log => t("spacing-log"),
        Spacing::Linear => t("spacing-linear"),
    }
}

/// そろえられない訳。
pub fn unaligned(why: Unaligned) -> String {
    match why {
        Unaligned::NotNumber => t("align-why-not-number"),
        Unaligned::Spacing => t("align-why-spacing"),
        Unaligned::Unit => t("align-why-unit"),
    }
}

/// 点 `i` の欄 `dim` を画面に出す字（表のセル・選んだ点・吹き出し）。点の欄の字を出す所は、みなこれを通す
/// （名の無い印を、その言語の字にする。[`name`]）。並べ替えや選んだ点の鍵のように、値として使う所は通さない。
pub fn field(view: &View, dim: Dim, i: usize) -> String {
    name(&view.text(dim, i))
}

/// 名（カテゴリの欄の値）を画面に出す字。名の無い印（[`NO_NAME`]。答えの値）だけを、その言語の字にする。
pub fn name(name: &str) -> String {
    if name == NO_NAME {
        t("name-none")
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 欄の名と刻み方の名() {
        assert_eq!(
            Dim::ALL.map(dim),
            [
                "時刻",
                "モデル",
                "役割",
                "課題",
                "席",
                "手伝いの種類",
                "金額 (USD)",
                "1 回あたりの金額 (USD)",
                "入力トークン",
                "出力トークン",
                "cache 読みトークン",
                "cache 書きトークン",
                "回の数",
                "文脈の長さ",
            ]
            .map(str::to_owned)
        );
        assert_eq!(
            Spacing::ALL.map(spacing),
            ["log", "等間隔"].map(str::to_owned)
        );
    }

    #[test]
    fn 名の無い印だけを言語の字にする() {
        assert_eq!(name(NO_NAME), "（無し）");
        assert_eq!(name("tpm"), "tpm");
    }

    #[test]
    fn 数え上げは数で差し込む() {
        assert_eq!(
            t_args("table-count", &[("count", 2573_usize.into())]),
            "2573 点"
        );
    }

    // 2 つの should_panic は、試験と手元（debug_assertions）の時だけ。release では panic せず、鍵の字を返す。
    #[test]
    #[cfg_attr(not(debug_assertions), ignore)]
    #[should_panic(expected = "訳の字を引けない（no-such-key）")]
    fn 引けない鍵は試験で落ちる() {
        t("no-such-key");
    }

    #[test]
    #[cfg_attr(not(debug_assertions), ignore)]
    #[should_panic(expected = "訳の字を引けない（table-count）")]
    fn 変数の抜けは試験で落ちる() {
        t("table-count");
    }
}
