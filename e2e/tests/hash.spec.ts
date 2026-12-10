// 入口の URL の `#` の引数（初めの期間と欄の割り当て。docs/src/ui.md の「URL の引数」）。
// canvas の中の部品（期間の選び・欄の選び・「読み直す」）は DOM から押せないので、期間と欄は、この引数で替えて見る。
import { expect, test } from '@playwright/test';
import { SAMPLE, body, collectProblems, expectCounts, expectSlots, openReady } from './helpers';

const DAY = 24 * 3_600_000;

test('#days で初めの期間が替わり、読む期間と行の数が替わる', async ({ page }) => {
  const problems = collectProblems(page);
  for (const [days, counts] of [
    // 7 日: 10 日前の行が外れる。
    [7, SAMPLE.week],
    [31, SAMPLE.month],
    // 90 日: 40 日前の行も入る。
    [90, SAMPLE.quarter],
  ] as const) {
    const rows = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/frame');
    // hash だけが違う URL は、開き直しにならない。入口の外へ出てから開く（画面は、開いた時に 1 度だけ hash を読む）。
    await page.goto('about:blank');
    await openReady(page, `/#days=${days}`);
    const asked = new URL((await rows).url()).searchParams;
    expect(Date.parse(asked.get('to') ?? '') - Date.parse(asked.get('from') ?? ''), `${days} 日`).toBe(days * DAY);
    await expectCounts(page, counts);
    // 欄の割り当ては、既定のまま。
    await expectSlots(page, 'time', 'cost', 'model', 'outputTokens');
    await expect(body(page)).toHaveAttribute('data-truncated', 'false');
  }
  expect(problems).toEqual([]);
});

test('#hours=1 と #days=1 で、今から 1 時間・1 日を遡って読む（見本の行は 2 時間ほど前なので、1 時間には無い）', async ({ page }) => {
  const problems = collectProblems(page);
  for (const [hash, span, counts] of [
    // 届く遅れ（docs/src/ui.md の「期間と読み直し」）のとおり、直近 1 時間に行は無い。行が無い旨を出して ready。
    ['hours=1', 3_600_000, { rows: 0, points: 0 }],
    // 1 日: 直近の 6 行（7 日と同じ。10 日前の行は外れる）。
    ['days=1', DAY, SAMPLE.week],
  ] as const) {
    const rows = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/frame');
    await page.goto('about:blank');
    await openReady(page, `/#${hash}`);
    const asked = new URL((await rows).url()).searchParams;
    expect(Date.parse(asked.get('to') ?? '') - Date.parse(asked.get('from') ?? ''), hash).toBe(span);
    await expectCounts(page, counts);
  }
  expect(problems).toEqual([]);
});

test('#x・#y・#color・#size で欄の割り当てが替わる', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#x=model&y=apiRequestCount&color=role&size=cost');
  await expectSlots(page, 'model', 'apiRequestCount', 'role', 'cost');
  // 期間は、既定の 31 日のまま。
  await expectCounts(page, SAMPLE.month);

  // 期間と欄を一緒に。
  await page.goto('about:blank');
  await openReady(page, '/#days=7&x=session&y=peakTotalInputTokens&color=key&size=inputTokens');
  await expectSlots(page, 'session', 'peakTotalInputTokens', 'key', 'inputTokens');
  await expectCounts(page, SAMPLE.week);

  // 1 リクエストあたりの金額の欄（t-jyst）も、id で割り当てられ、既定は log。
  await page.goto('about:blank');
  await openReady(page, '/#x=costPerResponse&y=cost');
  await expectSlots(page, 'costPerResponse', 'cost', 'model', 'outputTokens');
  await expect(body(page)).toHaveAttribute('data-x-scale', 'log');
  expect(problems).toEqual([]);
});

test('名を替えた列の前の id（turns・maxContext）の URL は、今の列で開く（t-m4kv）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#x=turns&y=maxContext&color=role&size=turns');
  await expectSlots(page, 'apiRequestCount', 'peakTotalInputTokens', 'role', 'apiRequestCount');
  await expectCounts(page, SAMPLE.month);

  // 空間の既定の例の前の形（z=turns&size=turns）。
  await page.goto('about:blank');
  await openReady(page, '/#view=space&z=turns&size=maxContext');
  await expect(body(page)).toHaveAttribute('data-z', 'apiRequestCount');
  await expect(body(page)).toHaveAttribute('data-size', 'peakTotalInputTokens');
  expect(problems).toEqual([]);
});

test('#xscale・#yscale・#zscale で軸の刻み方が替わり、欄の既定は log と等間隔', async ({ page }) => {
  const problems = collectProblems(page);
  // 初め: X は時刻（刻み方を選べない）、Y は金額（既定は log）。Z は空間の枚が見えている時だけ。
  await openReady(page, '/');
  await expect(body(page)).toHaveAttribute('data-x-scale', '');
  await expect(body(page)).toHaveAttribute('data-y-scale', 'log');
  await expect(body(page)).toHaveAttribute('data-z-scale', '');

  // Y を等間隔に。欄の引数の前に書いても効く。
  await page.goto('about:blank');
  await openReady(page, '/#yscale=linear&y=cost&x=peakTotalInputTokens&xscale=log');
  await expectSlots(page, 'peakTotalInputTokens', 'cost', 'model', 'outputTokens');
  await expect(body(page)).toHaveAttribute('data-x-scale', 'log');
  await expect(body(page)).toHaveAttribute('data-y-scale', 'linear');
  await expectCounts(page, SAMPLE.month);

  // 空間の Z を等間隔に。知らない値（Log）は読み飛ばし、Y（役割）は数でないので空。
  await page.goto('about:blank');
  await openReady(page, '/#view=space&zscale=linear&z=apiRequestCount&yscale=Log');
  await expect(body(page)).toHaveAttribute('data-z', 'apiRequestCount');
  await expect(body(page)).toHaveAttribute('data-z-scale', 'linear');
  await expect(body(page)).toHaveAttribute('data-y-scale', '');
  expect(problems).toEqual([]);
});

test('#align でそろえる軸が替わり、同じ単位の log どうしは既定でそろう（data-align・data-align-note）', async ({ page }) => {
  const problems = collectProblems(page);
  // 初めの割り当て（時刻 × 金額）には、そろえられる軸が無い。
  await openReady(page, '/');
  await expect(body(page)).toHaveAttribute('data-align', '');
  await expect(body(page)).toHaveAttribute('data-align-note', 'none');

  // cache 読み × 出力（どちらもトークンの log）: 既定でそろう。
  await page.goto('about:blank');
  await openReady(page, '/#x=cacheReadTokens&y=outputTokens');
  await expect(body(page)).toHaveAttribute('data-align', 'xy');
  await expect(body(page)).toHaveAttribute('data-align-note', 'aligned');

  // align= は、どれもチェックしない（欄の前に書いても効く）。
  await page.goto('about:blank');
  await openReady(page, '/#align=&x=cacheReadTokens&y=outputTokens');
  await expect(body(page)).toHaveAttribute('data-align', '');
  await expect(body(page)).toHaveAttribute('data-align-note', 'free');
  expect(problems).toEqual([]);
});

test('#x・#y で金額の内訳の欄（cache 読みの金額・cache 書きの金額）を選べる', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#x=cacheReadCost&y=cacheWriteCost');
  await expectSlots(page, 'cacheReadCost', 'cacheWriteCost', 'model', 'outputTokens');
  await page.goto('about:blank');
  await openReady(page, '/#view=space&x=outputCost&y=inputCost&z=cost');
  await expect(body(page)).toHaveAttribute('data-z', 'cost');
  expect(problems).toEqual([]);
});

test('知らない名と値は読み飛ばし、そこは既定のまま', async ({ page }) => {
  const problems = collectProblems(page);
  // days=8 は選べない期間、y=nope は知らない欄、zoom は知らない名。読める x と size だけが替わる。
  await openReady(page, '/#days=8&x=agent&y=nope&zoom=2&size=apiRequestCount');
  await expectSlots(page, 'agent', 'cost', 'model', 'apiRequestCount');
  await expectCounts(page, SAMPLE.month);
  expect(problems).toEqual([]);
});

test('開き直す（reload）と、同じ引数のまま読み直す', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#days=7&color=session');
  await expectSlots(page, 'time', 'cost', 'session', 'outputTokens');
  await expectCounts(page, SAMPLE.week);
  const before = await body(page).getAttribute('data-as-of');
  expect(before).toBeTruthy();

  const rows = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/frame');
  await page.reload();
  await rows;
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expectSlots(page, 'time', 'cost', 'session', 'outputTokens');
  await expectCounts(page, SAMPLE.week);
  // 読み直したので、最後に読めた時刻（castlist の答えの時刻。ミリ秒まで）が進む。
  const after = await body(page).getAttribute('data-as-of');
  expect(Date.parse(after ?? '')).toBeGreaterThan(Date.parse(before ?? ''));
  expect(problems).toEqual([]);
});
