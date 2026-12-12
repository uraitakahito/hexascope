// 試験の道具。
import { expect, type Page } from '@playwright/test';
import { request as httpRequest, type IncomingHttpHeaders } from 'node:http';
import { inflateSync } from 'node:zlib';

/** 試験の castlist（playwright.config.ts が起こす）。見本の行を置く時に、直に送る（hexascope は書く道を持たない）。 */
export const CASTLIST = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_CASTLIST_PORT}`;

/** 見本の行を読める hexascope（baseURL と同じ）。 */
export const HEXASCOPE = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_PORT}`;

/** castlist に届かない hexascope（だれも待ち受けていない port に向けて起こした物）。 */
export const DOWN = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_DOWN_PORT}`;

/** agent type の解説の JSON の URL を設定した hexascope（castlist は上と同じ。playwright.config.ts の 5 つ目）。 */
export const WITH_DOCS = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_DOCS_PORT}`;

/** roster の docs の代わり（e2e/docs-stub.mjs）。 */
export const DOCS_STUB = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_DOCS_STUB_PORT}`;

/** 外のデータソース（e2e/frame-stub.mjs。名は e2e）を設定した hexascope（castlist は上と同じ。playwright.config.ts の 7 つ目）。 */
export const WITH_SOURCES = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_SOURCES_PORT}`;

/** 外のデータソースの代わり（e2e/frame-stub.mjs）。 */
export const FRAME_STUB = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_FRAME_STUB_PORT}`;

/** 外のデータソースを 2 つ（frame-stub.mjs の e2e と tracker）設定した hexascope（castlist は上と同じ。playwright.config.ts の 8 つ目）。 */
export const WITH_JOINS = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_JOINS_PORT}`;

/** castlist を外のデータソースとして読む hexascope（castlist の frame の口に中継する。組み込みの翻訳を通らない。playwright.config.ts の 9 つ目）。 */
export const EXTERNAL = `http://127.0.0.1:${process.env.HEXASCOPE_E2E_EXTERNAL_PORT}`;

/**
 * frame-stub.mjs の tracker の表が述べる結び（tracker の課題の見積もりの表と、e2e の usage の表を、課題で結ぶ。課題の表の
 * 課題をみな残す）を、画面が結んだ時の数。
 */
export const JOINED = {
  id: 'issue-cost',
  /** データソースのまま（tracker の既定の表）: 4 行・4 点（課題 A-1・A-2・A-3 と、課題の無い行）。 */
  source: { rows: 4, points: 4 },
  /** 結んだ点: 素の行は 4 + 5 行・点は課題の表の課題ごとに 3 つ。 */
  counts: { rows: 9, points: 3 },
  /** 結んだ点の欄（画面の一般の決め方で埋める。散布図）。 */
  slots: { x: '0.time', y: '0.points', color: 'issue', size: '0.points' },
  /**
   * 結べなかった物（表ごとに <鍵の無い行>/<相手の無い鍵>。主の量の和）: 課題の表は課題の無い行の見積もり 1、使用量の表は
   * 課題の無い行の額 0.25 と、課題の表に無い B-9 の額 4。
   */
  unmatched: '1/0,0.25/4',
};

/** 外のデータソース（frame-stub.mjs）の frame を、画面が数えた時の数と、手がかりの初めの割り当て（散布図）。 */
export const STUB = {
  name: 'e2e',
  /** 5 行・4 点（同じ 1 時間の枠・同じ repo の初めの 2 行が、1 点にまとまる）。 */
  counts: { rows: 5, points: 4 },
  slots: { x: 'time', y: 'minutes', color: 'repo', size: 'runs' },
};

/**
 * 見本の行（tests/seed.setup.ts が置く）を、画面が数えた時の数。
 * 置くのは 8 行: 直近の 6 行（うち 2 行は、同じセッション・同じ 10 分の枠・同じモデル・同じ agent type で、1 点にまとまる）と、
 * 10 日前の 1 行と、40 日前の 1 行。
 */
export const SAMPLE = {
  /** 直近 7 日: 6 行・5 点。 */
  week: { rows: 6, points: 5 },
  /** 直近 31 日（初めの期間）: 7 行・6 点。 */
  month: { rows: 7, points: 6 },
  /** 直近 90 日: 8 行・7 点。 */
  quarter: { rows: 8, points: 7 },
};

/** console の誤り・script の例外・CSP の違反を集める。警告（egui の `Canvas2D … willReadFrequently` など）は数えない。 */
export function collectProblems(page: Page): string[] {
  const problems: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error') problems.push(`console: ${message.text()}`);
  });
  page.on('pageerror', (error) => problems.push(`pageerror: ${error.message}`));
  void page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) => console.error(`csp: ${e.violatedDirective} ${e.blockedURI}`));
  });
  return problems;
}

/** `document.body` の `data-` の欄（画面が書く今の状態。docs/src/ui.md の「`data-` の欄」）。 */
export const body = (page: Page) => page.locator('body');

/** 入口（`url`）を開き、画面が行を出す（`data-state` が `ready`）まで待つ。 */
export async function openReady(page: Page, url = '/'): Promise<void> {
  await page.goto(url);
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
}

/** 欄の割り当て（`data-x`・`data-y`・`data-color`・`data-size`）。 */
export async function expectSlots(page: Page, x: string, y: string, color: string, size: string): Promise<void> {
  await expect(body(page)).toHaveAttribute('data-x', x);
  await expect(body(page)).toHaveAttribute('data-y', y);
  await expect(body(page)).toHaveAttribute('data-color', color);
  await expect(body(page)).toHaveAttribute('data-size', size);
}

/** 行の数と点の数（`data-rows`・`data-points`）。 */
export async function expectCounts(page: Page, counts: { rows: number; points: number }): Promise<void> {
  await expect(body(page)).toHaveAttribute('data-rows', String(counts.rows));
  await expect(body(page)).toHaveAttribute('data-points', String(counts.points));
}

export type Raw = { status: number; headers: IncomingHttpHeaders; body: Buffer };

/** HTTP の答えを、そのまま取る（縮めた本文を開かない。Playwright の `request` は、gzip の本文を自分で開く）。 */
export function raw(url: string, headers: Record<string, string> = {}): Promise<Raw> {
  return new Promise((resolve, reject) => {
    httpRequest(url, { headers }, (response) => {
      const chunks: Buffer[] = [];
      response.on('data', (chunk: Buffer) => chunks.push(chunk));
      response.on('end', () => resolve({ status: response.statusCode ?? 0, headers: response.headers, body: Buffer.concat(chunks) }));
      response.on('error', reject);
    })
      .on('error', reject)
      .end();
  });
}

/**
 * PNG（Playwright の写し。8 bit の RGB か RGBA・interlace なし）の大きさと、色の数を数える。
 * 絵の比べはしない: 「1 色で塗りつぶした絵ではない」ことを見るためだけに使う。
 */
export function pngColors(png: Buffer): { width: number; height: number; colors: number } {
  const { width, height, pixels } = pngPixels(png);
  const colors = new Set(pixels.map(([r, g, b]) => (r << 16) | (g << 8) | b));
  return { width, height, colors: colors.size };
}

/** PNG（Playwright の写し。8 bit の RGB か RGBA・interlace なし）の大きさと、画素の色（RGB。左上から行ごと）。 */
function pngPixels(png: Buffer): { width: number; height: number; pixels: [number, number, number][] } {
  expect(png.subarray(1, 4).toString('latin1'), 'PNG の頭').toBe('PNG');
  let width = 0;
  let height = 0;
  let channels = 0;
  const data: Buffer[] = [];
  for (let at = 8; at < png.length; ) {
    const length = png.readUInt32BE(at);
    const type = png.subarray(at + 4, at + 8).toString('latin1');
    const chunk = png.subarray(at + 8, at + 8 + length);
    if (type === 'IHDR') {
      width = chunk.readUInt32BE(0);
      height = chunk.readUInt32BE(4);
      // 色の深さ 8 bit・色の型 2（RGB）か 6（RGBA）・interlace なし。
      expect([chunk[8], chunk[12]], 'PNG の色の深さと interlace').toEqual([8, 0]);
      channels = { 2: 3, 6: 4 }[chunk[9]] ?? 0;
      expect(channels, `PNG の色の型（${chunk[9]}）`).toBeGreaterThan(0);
    }
    if (type === 'IDAT') data.push(chunk);
    at += 12 + length;
  }
  const packed = inflateSync(Buffer.concat(data));
  const stride = width * channels;
  const pixels: [number, number, number][] = [];
  let above = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const filter = packed[y * (stride + 1)];
    const row = Buffer.from(packed.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    // 行ごとの filter（0 なし・1 左・2 上・3 左と上の平均・4 Paeth）を戻す。
    for (let i = 0; i < stride; i++) {
      const left = i >= channels ? row[i - channels] : 0;
      const up = above[i];
      const corner = i >= channels ? above[i - channels] : 0;
      let predicted = 0;
      if (filter === 1) predicted = left;
      else if (filter === 2) predicted = up;
      else if (filter === 3) predicted = (left + up) >> 1;
      else if (filter === 4) {
        const p = left + up - corner;
        const [a, b, c] = [Math.abs(p - left), Math.abs(p - up), Math.abs(p - corner)];
        predicted = a <= b && a <= c ? left : b <= c ? up : corner;
      }
      row[i] = (row[i] + predicted) & 0xff;
    }
    for (let x = 0; x < stride; x += channels) pixels.push([row[x], row[x + 1], row[x + 2]]);
    above = row;
  }
  return { width, height, pixels };
}

/** 空間の地の色（crates/app/src/theme.rs の BG）。 */
export const SPACE_BG: [number, number, number] = [13, 16, 22];

/** 画面の字の色（crates/app/src/theme.rs の FG）。空間の原点の丸も、この色で塗る。 */
export const FG: [number, number, number] = [226, 232, 242];

/**
 * 時の窓の外の点（灰）を、空間の地の上に描いた時の色（crates/app/src/theme.rs の OUTSIDE (110, 116, 128) を、
 * OUTSIDE_FADE（0.5）の濃さで SPACE_BG に重ねた物。画面は gamma の値のまま重ねる）。
 */
export const OUTSIDE_SEEN: [number, number, number] = [62, 66, 75];

/**
 * 画面の `data-probe`（時の窓の内の、いちばん手前に描いた点の中心。画面の点の単位の `x,y`）か、ほかの同じ形の印
 * （`data-probe-outside`。窓の外の点）の所の、写しの画素の色。
 * 点が本当に描かれたか（GPU の描きが何も出さなくても、ほかの印は替わらない）を、その画素が地の色でないことで見る。
 */
export async function probeColor(page: Page, marker = 'data-probe'): Promise<[number, number, number]> {
  return (await probeColors(page, marker, 0))[0];
}

/**
 * probeColor の印の所を中心に、上下左右に `reach` 画素ずつ広げた四角の、写しの画素の色（左上から行ごと）。
 * 窓の外の灰の点は透けて（OUTSIDE_SEEN）、点の下の格子の線も透けて見える。点のカテゴリの散らしは見本の行を置いた
 * 時刻（10 分の枠）で決まるので、点の中心の 1 画素に格子の線が掛かるかは、試験を流した時刻で替わる。その時は、周りの
 * 画素で点の色を見る。
 */
export async function probeColors(page: Page, marker: string, reach: number): Promise<[number, number, number][]> {
  const probe = await body(page).getAttribute(marker);
  expect(probe, `${marker} が在る`).toMatch(/^\d+(\.\d+)?,\d+(\.\d+)?$/);
  const [x, y] = probe!.split(',').map(Number);
  const side = 2 * reach + 1;
  const clip = { x: Math.round(x) - reach, y: Math.round(y) - reach, width: side, height: side };
  return pngPixels(await page.screenshot({ clip })).pixels;
}

/** 2 つの色の、成分ごとの差のいちばん大きい物。 */
export function colorGap(a: [number, number, number], b: [number, number, number]): number {
  return Math.max(...a.map((v, i) => Math.abs(v - b[i])));
}
