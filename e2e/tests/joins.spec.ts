// 結びの点の種類（docs/src/ui.md の「点の種類」）。castlist だけの hexascope（baseURL）でも、castlist の使用量の表が出来事の表
// との結び usage-events を述べるので、段が出る（相手の castlist は出した版の castlist-server。出来事は、見本のセッションを置いた時に
// castlist が残す物）。ほかの相手は、外のデータソースを 2 つ（e2e/frame-stub.mjs の e2e と tracker）設定した
// hexascope（playwright.config.ts の 8 つ目）。tracker の既定の表（課題の見積もり）が、自分の表と e2e の usage の表（課題を
// 持つ使用量）の結び issue-cost を述べる（データソースをまたぐ結び）。点の種類の button と右の盤の字は canvas の中なので、画面が
// data-kinds-at に書く中心を押し、data- の欄で確かめる。
import { expect, test, type Page } from '@playwright/test';
import { HEXASCOPE, JOINED, SAMPLE, WITH_JOINS, body, collectProblems, expectCounts, expectSlots, openReady } from './helpers';

/** 点の種類の段の `k` 番目の button の中心（`data-kinds-at`。0 は「データソースのまま」）。 */
async function kindAt(page: Page, k: number): Promise<{ x: number; y: number }> {
  const text = (await body(page).getAttribute('data-kinds-at')) ?? '';
  expect(text, 'data-kinds-at').toMatch(/^\d+(\.\d+)?,\d+(\.\d+)?(;\d+(\.\d+)?,\d+(\.\d+)?)+$/);
  const [x, y] = text.split(';')[k].split(',').map(Number);
  return { x, y };
}

/** `/api/frame` の問いで、データソース `source`（castlist は無い）の表 `table`（既定の表は無い）の物か。 */
const frameOf = (source: string | null, table: string | null) => (r: { url(): string }) => {
  const url = new URL(r.url());
  return url.pathname === '/api/frame' && url.searchParams.get('source') === source && url.searchParams.get('table') === table;
};

test('結びを述べるデータソースなら点の種類の段を出し、結びを選ぶと表をみな読んで結び、点の数・欄・注・素の行が替わる', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${WITH_JOINS}/#source=tracker&view=space`);
  await expect(body(page)).toHaveAttribute('data-source', 'tracker');
  await expect(body(page)).toHaveAttribute('data-sources', 'castlist,e2e,tracker');
  await expect(body(page)).toHaveAttribute('data-kind', 'source');
  await expect(body(page)).toHaveAttribute('data-joined', '');
  await expect(body(page)).toHaveAttribute('data-kinds', JOINED.id);
  await expect(body(page)).toHaveAttribute('data-unmatched', '');
  await expectCounts(page, JOINED.source);

  // 結びを選ぶ: tracker の既定の表と、e2e の usage の表を読む。
  const tracker = page.waitForResponse(frameOf('tracker', null));
  const usage = page.waitForResponse(frameOf('e2e', 'usage'));
  const join = await kindAt(page, 1);
  await page.mouse.click(join.x, join.y);
  expect((await tracker).status()).toBe(200);
  expect((await usage).status()).toBe(200);
  await expect(body(page)).toHaveAttribute('data-joined', JOINED.id);
  await expect(body(page)).toHaveAttribute('data-kind', 'joined');
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expectCounts(page, JOINED.counts);
  await expect(body(page)).toHaveAttribute('data-unmatched', JOINED.unmatched);
  await expect(body(page)).toHaveAttribute('data-join-failure', '');
  // 結びはデータソースをまたぐので、データソースの切り替えは出さない。
  await expect(body(page)).toHaveAttribute('data-sources', '');
  // 点の種類を替えると、落ち着いてから URL の # を今の条件に書き替える（結びはデータソースをまたぐので source は書かない）。
  await expect(page).toHaveURL(new RegExp(`#view=space&points=${JOINED.id}$`));
  await test.info().attach('joins-space', { body: await page.screenshot(), contentType: 'image/png' });

  // 点を選ぶ: 右の盤に、表ごとの素の行（課題の表は、どの点も 1 行）。
  await expect(body(page)).toHaveAttribute('data-probe', /^\d+(\.\d+)?,\d+(\.\d+)?$/);
  const [x, y] = (await body(page).getAttribute('data-probe'))!.split(',').map(Number);
  await page.mouse.click(x, y);
  await expect(body(page)).not.toHaveAttribute('data-selected', '');
  await expect(body(page)).toHaveAttribute('data-raw-rows', /^1,\d+$/);
  await test.info().attach('joins-raw-rows', { body: await page.screenshot(), contentType: 'image/png' });

  // データソースのままに戻す: tracker の既定の表を読み直し、データソースの切り替えも戻る。
  const back = page.waitForResponse(frameOf('tracker', null));
  const raw = await kindAt(page, 0);
  await page.mouse.click(raw.x, raw.y);
  expect((await back).status()).toBe(200);
  await expect(body(page)).toHaveAttribute('data-kind', 'source');
  await expect(body(page)).toHaveAttribute('data-joined', '');
  await expectCounts(page, JOINED.source);
  await expect(body(page)).toHaveAttribute('data-sources', 'castlist,e2e,tracker');
  await expect(body(page)).toHaveAttribute('data-unmatched', '');
  await expect(body(page)).toHaveAttribute('data-raw-rows', '');
  // データソースのままに戻すと、URL の # も戻る（書く並びの字）。
  await expect(page).toHaveURL(/#view=space&source=tracker$/);
  expect(problems).toEqual([]);
});

test('散布図でも、結んだ点の欄は結んだ点の列（<表の番号>.<列の名> と鍵の列）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${WITH_JOINS}/#source=tracker`);
  const join = await kindAt(page, 1);
  await page.mouse.click(join.x, join.y);
  await expect(body(page)).toHaveAttribute('data-joined', JOINED.id);
  await expectCounts(page, JOINED.counts);
  await expectSlots(page, JOINED.slots.x, JOINED.slots.y, JOINED.slots.color, JOINED.slots.size);
  await test.info().attach('joins-scatter', { body: await page.screenshot(), contentType: 'image/png' });
  expect(problems).toEqual([]);
});

test('#points=<結びの id> で開くと、データソースの既定の表から結びを探して結び、#source= より勝つ', async ({ page }) => {
  const problems = collectProblems(page);
  const usage = page.waitForResponse(frameOf('e2e', 'usage'));
  await openReady(page, `${WITH_JOINS}/#source=e2e&points=${JOINED.id}`);
  expect((await usage).status()).toBe(200);
  await expect(body(page)).toHaveAttribute('data-joined', JOINED.id);
  await expect(body(page)).toHaveAttribute('data-kind', 'joined');
  await expectCounts(page, JOINED.counts);
  await expect(body(page)).toHaveAttribute('data-unmatched', JOINED.unmatched);
  // 今のデータソースは、結びを述べたデータソース（データソースのままに戻すと、そのデータソース）。
  await expect(body(page)).toHaveAttribute('data-source', 'tracker');
  await expect(body(page)).toHaveAttribute('data-sources', '');
  expect(problems).toEqual([]);
});

test('#points= の結びがどのデータソースにも無ければ、データソースのまま（castlist）で開き、data-join-failure は missing', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${WITH_JOINS}/#points=nope`);
  await expect(body(page)).toHaveAttribute('data-kind', 'source');
  await expect(body(page)).toHaveAttribute('data-joined', '');
  await expect(body(page)).toHaveAttribute('data-join-failure', 'missing');
  await expect(body(page)).toHaveAttribute('data-source', 'castlist');
  await expectCounts(page, SAMPLE.month);
  expect(problems).toEqual([]);
});

test('castlist だけでも、点の種類に「セッションごとの使用量と出来事の数」が出て、選ぶと使用量と出来事の表を読んでセッションで結ぶ', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${HEXASCOPE}/`);
  await expect(body(page)).toHaveAttribute('data-sources', '');
  await expect(body(page)).toHaveAttribute('data-kind', 'source');
  // 仕事の表との結び usage-work（castlist 3.1.0 から）も並ぶ。段の 1 つ目の結びが usage-events。
  await expect(body(page)).toHaveAttribute('data-kinds', 'usage-events,usage-work');
  await expectCounts(page, SAMPLE.month);

  // castlist には source を付けず、表の名（usage・events）を付けて読む。
  const usage = page.waitForResponse(frameOf(null, 'usage'));
  const events = page.waitForResponse(frameOf(null, 'events'));
  const join = await kindAt(page, 1);
  await page.mouse.click(join.x, join.y);
  expect((await usage).status()).toBe(200);
  expect((await events).status()).toBe(200);
  await expect(body(page)).toHaveAttribute('data-joined', 'usage-events');
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-join-failure', '');
  // 点は、31 日の内に使用量の在るセッション（se.1・tpm.1・other.1）ごと。結べなかった物は 2 つの表の分。
  await expect(body(page)).toHaveAttribute('data-points', '3');
  await expect(body(page)).toHaveAttribute('data-unmatched', /^[^,]+\/[^,]+,[^,]+\/[^,]+$/);
  await test.info().attach('joins-castlist', { body: await page.screenshot(), contentType: 'image/png' });
  expect(problems).toEqual([]);
});
