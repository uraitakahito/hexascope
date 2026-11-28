// 空間の画面（3D。docs/src/ui.md の「空間」）。canvas の中の部品（上の帯の切り替え）は DOM から押せないので、
// 入口の URL の `#view=space` で開いて見る。
import { expect, test } from '@playwright/test';
import { SAMPLE, SPACE_BG, body, collectProblems, colorGap, expectCounts, expectSlots, openReady, pngColors, probeColor } from './helpers';

test('#view=space で開くと、空間の画面を既定の割り当てで出し、点を GPU で描く（console の誤りと CSP の違反は 0）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space');
  await expect(body(page)).toHaveAttribute('data-view', 'space');
  // 画面の割り: 上の tab の箱は空間を開き、下は表。
  await expect(body(page)).toHaveAttribute('data-panes', 'space,table');
  // 空間の既定の割り当て: X = モデル・Y = 役割・Z = 出力トークン・色 = 金額・大きさ = 回の数。
  await expectSlots(page, 'model', 'role', 'cost', 'turns');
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

test('#view=space&z=turns&x=role で、空間の割り当てが替わる', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space&z=turns&x=role');
  await expect(body(page)).toHaveAttribute('data-view', 'space');
  await expectSlots(page, 'role', 'role', 'cost', 'turns');
  await expect(body(page)).toHaveAttribute('data-z', 'turns');
  await expectCounts(page, SAMPLE.month);
  await expect(body(page)).toHaveAttribute('data-renderer', 'gpu');
  expect(problems).toEqual([]);
});

test('散布図で開くと、data-view は scatter で、data-z・data-selected・data-renderer は空（#x は散布図の割り当てに効く）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#x=role&z=turns');
  await expect(body(page)).toHaveAttribute('data-view', 'scatter');
  await expectSlots(page, 'role', 'cost', 'model', 'outputTokens');
  await expect(body(page)).toHaveAttribute('data-z', '');
  await expect(body(page)).toHaveAttribute('data-selected', '');
  await expect(body(page)).toHaveAttribute('data-renderer', '');
  expect(problems).toEqual([]);
});

test('既定の割りでは、散布図と表が見える（data-panes）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/');
  await expect(body(page)).toHaveAttribute('data-panes', 'scatter,table');
  await expect(body(page)).toHaveAttribute('data-view', 'scatter');
  expect(problems).toEqual([]);
});
