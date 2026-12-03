// 表と絞り（docs/src/ui.md の「表」）。表の行を押す試験は、画面の試験（crates/app/tests/screen.rs）で見る。ここは、入口の
// URL の `#filter` が、表の行と、窓の内の点と、空間で描く点を減らすことを見る。
import { expect, test } from '@playwright/test';
import { SAMPLE, body, collectProblems, openReady } from './helpers';

test('#filter=haiku で開くと、Haiku の点だけが表と図に残る', async ({ page }) => {
  const problems = collectProblems(page);
  // 直近 31 日の Haiku の点は 2 つ（u-other-1 と、10 日前の u-tpm-old）。
  await openReady(page, '/#view=space&filter=haiku');
  await expect(body(page)).toHaveAttribute('data-filter', 'haiku');
  // 表はしまってあり、字はしまった帯の絞りの欄に入る（表の行の数は、しまっていても数える）。
  await expect(body(page)).toHaveAttribute('data-sheet', 'shut');
  await expect(body(page)).toHaveAttribute('data-points', String(SAMPLE.month.points));
  await expect(body(page)).toHaveAttribute('data-listed', '2');
  await expect(body(page)).toHaveAttribute('data-inside', '2');
  await expect(body(page)).toHaveAttribute('data-drawn', '2');
  expect(problems).toEqual([]);
});

test('#filter=無し は、名の無い印（（無し））に合わない', async ({ page }) => {
  const problems = collectProblems(page);
  // other.1 の役割と課題は「（無し）」だが、その印には合わないので、どの点も残らない。
  await openReady(page, '/#filter=無し');
  await expect(body(page)).toHaveAttribute('data-filter', '無し');
  await expect(body(page)).toHaveAttribute('data-listed', '0');
  await expect(body(page)).toHaveAttribute('data-inside', '0');
  expect(problems).toEqual([]);
});

test('絞りが無ければ、表の行は窓の内の点と同じ数', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/');
  await expect(body(page)).toHaveAttribute('data-filter', '');
  await expect(body(page)).toHaveAttribute('data-listed', String(SAMPLE.month.points));
  await expect(body(page)).toHaveAttribute('data-inside', String(SAMPLE.month.points));
  expect(problems).toEqual([]);
});
