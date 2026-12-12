// データソースの切り替え（docs/src/ui.md の「データソース」）。相手は、データソースを 2 つ（既定の records と、e2e/frame-stub.mjs の e2e）
// 設定した hexascope（playwright.config.ts の 6 つ目）と、データソースが records だけの hexascope（baseURL）。切り替えの button は
// canvas の中なので、画面が data-sources-at に書く中心を押す。
import { expect, test, type Page } from '@playwright/test';
import { HEXASCOPE, RECORDS, SAMPLE, STUB, WITH_SOURCES, body, collectProblems, expectCounts, expectSlots, openReady } from './helpers';

/** データソースの切り替えの `k` 番目の button の中心（`data-sources-at`）。 */
async function sourceAt(page: Page, k: number): Promise<{ x: number; y: number }> {
  const text = (await body(page).getAttribute('data-sources-at')) ?? '';
  expect(text, 'data-sources-at').toMatch(/^\d+(\.\d+)?,\d+(\.\d+)?(;\d+(\.\d+)?,\d+(\.\d+)?)+$/);
  const [x, y] = text.split(';')[k].split(',').map(Number);
  return { x, y };
}

test('データソースが 1 つだけなら、切り替えを出さず、data-source はその（既定の）データソースの名', async ({ page, request }) => {
  const problems = collectProblems(page);
  await openReady(page, `${HEXASCOPE}/`);
  await expect(body(page)).toHaveAttribute('data-source', RECORDS);
  await expect(body(page)).toHaveAttribute('data-sources', '');
  await expect(body(page)).toHaveAttribute('data-sources-at', '');
  // 一覧は、既定のデータソースの名を述べる。一度読めたデータソースの項は、frame の題と、表の一覧（使用量・出来事・仕事。初めが
  // 既定の表）も持つ。
  expect(await (await request.get(`${HEXASCOPE}/api/sources`)).json()).toEqual({
    sources: [
      {
        name: RECORDS,
        kind: 'external',
        title: { ja: 'AI の記録（試験の見本）', en: 'AI records (test sample)' },
        tables: [
          { name: 'usage', label: { ja: '使用量', en: 'Usage' } },
          { name: 'events', label: { ja: '出来事', en: 'Events' } },
          { name: 'work', label: { ja: '仕事', en: 'Work' } },
        ],
      },
    ],
    default: RECORDS,
  });
  expect(problems).toEqual([]);
});

test('データソースが 2 つなら左の盤に切り替えを出し、押すとそのデータソースの frame で読み直し、欄と点の数が替わる', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${WITH_SOURCES}/`);
  await expect(body(page)).toHaveAttribute('data-sources', `${RECORDS},e2e`);
  await expect(body(page)).toHaveAttribute('data-source', RECORDS);
  await expectCounts(page, SAMPLE.month);
  await expectSlots(page, 'time', 'cost', 'model', 'outputTokens');

  // 既定でないデータソースへ: /api/frame に source=e2e を付けて読み、その frame の手がかりの割り当てで出す。
  const frame = page.waitForResponse((r) => {
    const url = new URL(r.url());
    return url.pathname === '/api/frame' && url.searchParams.get('source') === STUB.name;
  });
  const e2e = await sourceAt(page, 1);
  await page.mouse.click(e2e.x, e2e.y);
  expect((await frame).status()).toBe(200);
  await expect(body(page)).toHaveAttribute('data-source', STUB.name);
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expectCounts(page, STUB.counts);
  await expectSlots(page, STUB.slots.x, STUB.slots.y, STUB.slots.color, STUB.slots.size);
  // データソースを替えると、落ち着いてから URL の # を今の条件に書き替える。
  await expect(page).toHaveURL(new RegExp(`#source=${STUB.name}$`));
  await test.info().attach('sources-e2e', { body: await page.screenshot(), contentType: 'image/png' });

  // 既定のデータソースに戻す: source を付けずに読み、使用量の既定の割り当てに戻る。
  const back = page.waitForResponse((r) => {
    const url = new URL(r.url());
    return url.pathname === '/api/frame' && !url.searchParams.has('source');
  });
  const records = await sourceAt(page, 0);
  await page.mouse.click(records.x, records.y);
  expect((await back).status()).toBe(200);
  await expect(body(page)).toHaveAttribute('data-source', RECORDS);
  await expectCounts(page, SAMPLE.month);
  await expectSlots(page, 'time', 'cost', 'model', 'outputTokens');
  // 既定のデータソースに戻すと、書く物が無いので、URL の # を消す（既定のデータソースの名は URL に書かない）。
  await expect.poll(() => new URL(page.url()).hash).toBe('');
  await expect(page).not.toHaveURL(/#/);
  expect(problems).toEqual([]);
});

test('#source=e2e で開くと、そのデータソースで開く', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${WITH_SOURCES}/#source=e2e`);
  await expect(body(page)).toHaveAttribute('data-source', STUB.name);
  await expect(body(page)).toHaveAttribute('data-sources', `${RECORDS},e2e`);
  await expectCounts(page, STUB.counts);
  await expectSlots(page, STUB.slots.x, STUB.slots.y, STUB.slots.color, STUB.slots.size);
  expect(problems).toEqual([]);
});

test('#source= の名が無いデータソースなら、既定のデータソースで開く', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${WITH_SOURCES}/#source=nope`);
  await expect(body(page)).toHaveAttribute('data-source', RECORDS);
  await expectCounts(page, SAMPLE.month);
  expect(problems).toEqual([]);
});

test('#source= が前の名なら、今の名で開き、URL も今の名に書き替え、帯は出さない', async ({ page, request }) => {
  const problems = collectProblems(page);
  const listed = await (await request.get(`${WITH_SOURCES}/api/sources`)).json();
  expect(listed.aliases).toEqual({ 'e2e-old': 'e2e' });
  // 既定のデータソースは、設定の並びの初め（一覧も、設定の順）。
  expect(listed.default).toBe(RECORDS);
  expect(listed.sources.map((s: { name: string }) => s.name)).toEqual([RECORDS, 'e2e']);
  await openReady(page, `${WITH_SOURCES}/#source=e2e-old`);
  await expect(body(page)).toHaveAttribute('data-source', STUB.name);
  await expectCounts(page, STUB.counts);
  await expect.poll(() => new URL(page.url()).hash).toBe('#source=e2e');
  // 前の名の道は、server では読み替えない（画面だけが読み替える）。
  expect((await request.get(`${WITH_SOURCES}/api/frame?source=e2e-old`)).status()).toBe(404);
  // 一度読めたデータソースは、一覧に frame の題を持つ。
  const after = await (await request.get(`${WITH_SOURCES}/api/sources`)).json();
  const e2e = after.sources.find((s: { name: string }) => s.name === 'e2e');
  expect(e2e.title.ja).toMatch(/（試験の見本）$/);
  expect(problems).toEqual([]);
});
