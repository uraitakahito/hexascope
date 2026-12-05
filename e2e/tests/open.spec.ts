// 入口（/）を、本物の castlist を相手に、本物のブラウザで開く。見本の行は seed.setup.ts が castlist に置く。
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
  // 最後に読めた時刻は、castlist の答えの時刻（RFC 3339 の UTC）。
  await expect(body(page)).toHaveAttribute('data-as-of', /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z$/);

  // 画面が読むのは /api/frame だけ。期間は 31 日（from と to は、秒までの UTC）。
  const asked = new URL((await rows).url()).searchParams;
  const [from, to] = [asked.get('from') ?? '', asked.get('to') ?? ''];
  expect(to).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/);
  expect(Date.parse(to) - Date.parse(from)).toBe(31 * 24 * 3_600_000);

  expect(problems).toEqual([]);
});

test('canvas は窓と同じ大きさで、絵が描かれている（1 色の塗りつぶしではない）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page);

  const canvas = page.locator('canvas#screen');
  await expect(canvas).toBeVisible();
  await expect(page.locator('canvas')).toHaveCount(1);
  await expect(page.locator('#message')).toBeHidden();
  const viewport = page.viewportSize()!;
  // 画面の上の大きさは、窓と同じ。
  expect(await canvas.boundingBox()).toEqual({ x: 0, y: 0, width: viewport.width, height: viewport.height });
  // 描く面の大きさ（canvas の width・height）は、それに画面の密度を掛けた物（egui が合わせる）。
  await expect
    .poll(() => canvas.evaluate((c: HTMLCanvasElement) => [c.width, c.height, window.devicePixelRatio]))
    .toEqual([viewport.width, viewport.height, 1]);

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
