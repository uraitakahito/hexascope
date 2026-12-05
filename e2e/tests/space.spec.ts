// 空間の画面（3D。docs/src/ui.md の「空間」）。canvas の中の部品（上の帯の切り替え）は DOM から押せないので、
// 入口の URL の `#view=space` で開いて見る。
import { expect, test } from '@playwright/test';
import { FG, SAMPLE, SPACE_BG, body, collectProblems, colorGap, expectCounts, expectSlots, openReady, pngColors, probeColor } from './helpers';

test('#view=space で開くと、空間の画面を既定の割り当てで出し、点を GPU で描く（console の誤りと CSP の違反は 0）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space');
  await expect(body(page)).toHaveAttribute('data-view', 'space');
  // 画面の割り: 上の tab の箱は空間を開き、表はしまってある（下は、しまった帯）。
  await expect(body(page)).toHaveAttribute('data-panes', 'space');
  await expect(body(page)).toHaveAttribute('data-sheet', 'shut');
  // 空間の既定の割り当て: X = モデル・Y = 役割・Z = 出力トークン・色 = 金額・大きさ = リクエスト数。
  await expectSlots(page, 'model', 'role', 'cost', 'apiRequestCount');
  await expect(body(page)).toHaveAttribute('data-z', 'outputTokens');
  await expectCounts(page, SAMPLE.month);
  await expect(body(page)).toHaveAttribute('data-renderer', 'gpu');
  // 点が本当に描かれている: 描いた点の数は、点の数と同じ（既定の目では、箱の中の点はみな写る）。
  await expect(body(page)).toHaveAttribute('data-drawn', String(SAMPLE.month.points));
  // 点が本当に描かれている: いちばん手前の点の中心の画素は、空間の地の色でない（GPU の描きが何も出さなければ、
  // 地の色のまま。data-renderer と data-drawn は、描き手の有無と CPU の数え方なので、それでは分からない）。
  await expect
    .poll(async () => colorGap(await probeColor(page), SPACE_BG), { message: 'いちばん手前の点の画素と、地の色の差' })
    .toBeGreaterThan(40);
  // まだ点を選んでいない。
  await expect(body(page)).toHaveAttribute('data-selected', '');

  // canvas に絵が在る（1 色の塗りつぶしではない。色の数の数え方は open.spec.ts と同じ）。
  let shot = { width: 0, height: 0, colors: 0 };
  await expect
    .poll(async () => {
      shot = pngColors(await page.screenshot());
      return shot.colors;
    })
    .toBeGreaterThanOrEqual(8);
  const viewport = page.viewportSize()!;
  expect([shot.width, shot.height]).toEqual([viewport.width, viewport.height]);

  expect(problems).toEqual([]);
});

test('空間の原点の丸は、点の後に描くので、その画素は丸の色（字の色）で、引いて回すと動いた先でも同じ（console の誤りは 0）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space');
  await expect(body(page)).toHaveAttribute('data-renderer', 'gpu');
  await expect(body(page)).toHaveAttribute('data-origin', /^\d+(\.\d+)?,\d+(\.\d+)?$/);
  // 原点の丸（字の色）が描かれ、点に覆われていない: 丸の中心の画素は、字の色に近い（点が丸を覆えば、点の色になる）。
  await expect
    .poll(async () => colorGap(await probeColor(page, 'data-origin'), FG), { message: '原点の丸の画素と、字の色の差' })
    .toBeLessThan(40);
  // 引いて回す（空間の真ん中から右へ）。原点の印は動き、動いた先でも丸が描かれている。
  const before = await body(page).getAttribute('data-origin');
  const box = (await page.locator('canvas').boundingBox())!;
  const from = { x: box.x + box.width * 0.5, y: box.y + box.height * 0.35 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let k = 1; k <= 8; k++) await page.mouse.move(from.x + 15 * k, from.y + 3 * k);
  await page.mouse.up();
  // 指を空間の外（上の帯）へ逃がす（指を乗せた点の小さな枠が、原点の丸に重ならないように）。
  await page.mouse.move(box.x + 4, box.y + 4);
  await expect(body(page)).not.toHaveAttribute('data-origin', before!);
  await expect
    .poll(async () => colorGap(await probeColor(page, 'data-origin'), FG), { message: '回した後の原点の丸の画素と、字の色の差' })
    .toBeLessThan(40);
  expect(problems).toEqual([]);
});

test('#view=space&align=xy で空間の X・Y をそろえ、原点の丸は辺が替わっても描かれる（console の誤りは 0）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space&x=cacheWriteTokens&y=peakTotalInputTokens&xscale=linear&align=xy');
  await expect(body(page)).toHaveAttribute('data-view', 'space');
  await expect(body(page)).toHaveAttribute('data-x-scale', 'linear');
  await expect(body(page)).toHaveAttribute('data-align', 'xy');
  await expect(body(page)).toHaveAttribute('data-align-note', 'aligned');
  await expect(body(page)).toHaveAttribute('data-renderer', 'gpu');
  await expect(body(page)).toHaveAttribute('data-origin', /^\d+(\.\d+)?,\d+(\.\d+)?$/);
  // 原点（そろえた辺から決めた角）の丸が描かれ、点に覆われていない。
  await expect
    .poll(async () => colorGap(await probeColor(page, 'data-origin'), FG), { message: '原点の丸の画素と、字の色の差' })
    .toBeLessThan(40);
  expect(problems).toEqual([]);
});

test('空間のカテゴリの軸に区画の帯を描き（data-bands）、引いて回しても替わらない', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space&x=model&y=agent');
  await expect(body(page)).toHaveAttribute('data-renderer', 'gpu');
  // 種の行は名が 2〜3 個なので、どちらの軸も区画が太く、帯を描く（Z の出力トークンは数なので描かない）。
  await expect(body(page)).toHaveAttribute('data-bands', 'xy');
  // 引いて回しても、帯の軸は替わらない（既定の目で量る）。
  const before = await body(page).getAttribute('data-origin');
  const box = (await page.locator('canvas').boundingBox())!;
  const from = { x: box.x + box.width * 0.5, y: box.y + box.height * 0.35 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let k = 1; k <= 8; k++) await page.mouse.move(from.x + 15 * k, from.y + 3 * k);
  await page.mouse.up();
  await expect(body(page)).not.toHaveAttribute('data-origin', before!);
  await expect(body(page)).toHaveAttribute('data-bands', 'xy');
  expect(problems).toEqual([]);
});

// 別の試験にする: 同じ頁で `#` だけを替える goto は、頁を読み直さない（画面は `#` を開いた時にしか読まない）ので、
// 割り当てが替わらない。
test('空間の軸がみな数なら、区画の帯を描かない（data-bands は空）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space&x=cost&y=outputTokens&z=apiRequestCount');
  await expect(body(page)).toHaveAttribute('data-x', 'cost');
  await expect(body(page)).toHaveAttribute('data-bands', '');
  expect(problems).toEqual([]);
});

test('#view=space&z=apiRequestCount&x=role で、空間の割り当てが替わる', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space&z=apiRequestCount&x=role');
  await expect(body(page)).toHaveAttribute('data-view', 'space');
  await expectSlots(page, 'role', 'role', 'cost', 'apiRequestCount');
  await expect(body(page)).toHaveAttribute('data-z', 'apiRequestCount');
  await expectCounts(page, SAMPLE.month);
  await expect(body(page)).toHaveAttribute('data-renderer', 'gpu');
  expect(problems).toEqual([]);
});

test('散布図のカテゴリの軸に区画の帯を描き（data-scatter-bands）、空間の印とは別', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#x=model&y=cost');
  await expect(body(page)).toHaveAttribute('data-view', 'scatter');
  // 横のモデル（種の行は名が 2〜3 個）は帯を描く。縦の金額は数なので描かない。空間の印（data-bands）は空。
  await expect(body(page)).toHaveAttribute('data-scatter-bands', 'x');
  await expect(body(page)).toHaveAttribute('data-bands', '');
  expect(problems).toEqual([]);
});

// 別の試験にする（同じ頁で `#` だけを替える goto は、頁を読み直さない）。
test('散布図の軸がみな数なら、区画の帯を描かない（data-scatter-bands は空）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#x=cost&y=outputTokens');
  await expect(body(page)).toHaveAttribute('data-x', 'cost');
  await expect(body(page)).toHaveAttribute('data-scatter-bands', '');
  expect(problems).toEqual([]);
});

test('散布図で開くと、data-view は scatter で、data-z・data-selected・data-renderer は空（#x は散布図の割り当てに効く）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#x=role&z=apiRequestCount');
  await expect(body(page)).toHaveAttribute('data-view', 'scatter');
  await expectSlots(page, 'role', 'cost', 'model', 'outputTokens');
  await expect(body(page)).toHaveAttribute('data-z', '');
  await expect(body(page)).toHaveAttribute('data-selected', '');
  await expect(body(page)).toHaveAttribute('data-renderer', '');
  expect(problems).toEqual([]);
});

test('既定の割りでは、散布図が見え、表はしまってある（data-panes・data-sheet）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/');
  await expect(body(page)).toHaveAttribute('data-panes', 'scatter');
  await expect(body(page)).toHaveAttribute('data-sheet', 'shut');
  await expect(body(page)).toHaveAttribute('data-view', 'scatter');
  expect(problems).toEqual([]);
});
