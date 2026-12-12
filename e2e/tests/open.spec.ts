// 入口（/）を、本物の hexascope-server を相手に、本物のブラウザで開く。見本の行は、データソースの代わり（e2e/frame-stub.mjs の
// records）が返す。
// 画面は canvas 1 枚（egui）で DOM を持たないので、見るのは `document.body` の `data-` の欄と、canvas の写しと、console。
import { expect, test } from '@playwright/test';
import { SAMPLE, body, collectProblems, expectCounts, expectSlots, openReady, pngColors } from './helpers';

test('入口を開くと、見本の行を読んで、既定の割り当てで出す（console の誤りと CSP の違反は 0）', async ({ page }) => {
  const problems = collectProblems(page);
  const rows = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/frame');
  await openReady(page);
  await expect(page).toHaveTitle('hexascope');

  // 初めの期間は直近 31 日: 40 日前の行は入らず、同じ枠の 2 行は 1 点にまとまる。
  await expectCounts(page, SAMPLE.month);
  await expectSlots(page, 'time', 'cost', 'model', 'outputTokens');
  await expect(body(page)).toHaveAttribute('data-truncated', 'false');
  // 最後に読めた時刻は、データソースの答えの時刻（RFC 3339 の UTC）。
  await expect(body(page)).toHaveAttribute('data-as-of', /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z$/);

  // 画面が読むのは /api/frame だけ。期間は 31 日（from と to は、秒までの UTC）。
  const asked = new URL((await rows).url()).searchParams;
  const [from, to] = [asked.get('from') ?? '', asked.get('to') ?? ''];
  expect(to).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/);
  expect(Date.parse(to) - Date.parse(from)).toBe(31 * 24 * 3_600_000);

  expect(problems).toEqual([]);
});

// canvas の下の、許しの文への link の行の高さ（app.css の #licenses。行 15px と上下の余白 3px）。
const LICENSES_LINE = 18;

test('canvas は窓の幅と、下の link の行を除いた高さで、絵が描かれている（1 色の塗りつぶしではない）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page);

  const canvas = page.locator('canvas#screen');
  await expect(canvas).toBeVisible();
  await expect(page.locator('canvas')).toHaveCount(1);
  await expect(page.locator('#message')).toBeHidden();
  const viewport = page.viewportSize()!;
  // 画面の上の大きさは、窓の幅と、窓の高さから link の行を引いた物。
  const height = viewport.height - LICENSES_LINE;
  expect(await canvas.boundingBox()).toEqual({ x: 0, y: 0, width: viewport.width, height });
  // 描く面の大きさ（canvas の width・height）は、それに画面の密度を掛けた物（egui が合わせる）。
  await expect
    .poll(() => canvas.evaluate((c: HTMLCanvasElement) => [c.width, c.height, window.devicePixelRatio]))
    .toEqual([viewport.width, height, 1]);

  // 写しを取って、色の数を数える（絵の比べはしない）。地・盤・字・点で、少なくとも 8 色は在る。
  // `ready` を書いた枠が描き終わるまでの間が在るので、数が届くまで取り直す。
  let shot = { width: 0, height: 0, colors: 0 };
  await expect
    .poll(async () => {
      shot = pngColors(await page.screenshot());
      return shot.colors;
    })
    .toBeGreaterThanOrEqual(8);
  expect([shot.width, shot.height]).toEqual([viewport.width, viewport.height]);

  expect(problems).toEqual([]);
});

// 0.17.0 から 0.19.0 まで、link は canvas の右下の隅に重ねてあり、時の帯の棒（散布図）や右の盤（空間）に重なっていた（t-xkc3）。
// canvas の下の行に置くので、画面のどの部品にも重ならない。散布図と空間、広い窓と狭い窓で見る。
for (const [view, width, height] of [
  ['scatter', 1280, 800],
  ['space', 1280, 800],
  ['scatter', 900, 600],
  ['space', 900, 600],
] as const) {
  test(`licenses の link は canvas の下の行の右の端に在り、canvas に重ならない（${view}・${width}×${height}）`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openReady(page, `/#view=${view}`);
    await expect(body(page)).toHaveAttribute('data-panes', view);

    const link = page.locator('a#licenses');
    await expect(link).toBeVisible();
    await expect(link).toHaveAttribute('href', 'licenses/hexascope-web.third-party.txt');
    const canvas = (await page.locator('canvas#screen').boundingBox())!;
    const box = (await link.boundingBox())!;
    // link の上の端は canvas の下の端より下で、窓の内に収まり、右の端に寄っている。
    expect(box.y).toBeGreaterThanOrEqual(canvas.y + canvas.height);
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    expect(box.x + box.width).toBeGreaterThan(width - 10);
    expect(box.x + box.width).toBeLessThanOrEqual(width);
    // 時の帯（中央の下）は canvas の内に描くので、link とは重ならない。
    expect(canvas.y + canvas.height).toBe(height - LICENSES_LINE);
  });
}
