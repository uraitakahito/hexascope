// 条件を URL に書く（docs/src/ui.md の「URL の引数」）。画面で条件を替えると、落ち着いてから（0.3 秒。何かを引いている間と
// 再生している間は待つ）URL の # を、履歴を増やさずに今の条件に書き替える。読み込み直すと、その # を読んで同じ条件で開く。
// 開いただけでは書かない。
import { expect, test } from '@playwright/test';
import { STUB, WITH_SOURCES, body, collectProblems, expectSlots, openReady } from './helpers';

/** 書き替えを待つ時間（0.3 秒）より十分長く待つ。 */
const SETTLED = 1_000;

const hash = (page: import('@playwright/test').Page) => new URL(page.url()).hash;

test('開いただけでは、URL の # を書き替えない（並びが書く並びと違っても）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#x=model&view=space&days=7');
  await expect(body(page)).toHaveAttribute('data-view', 'space');
  await page.waitForTimeout(SETTLED);
  expect(hash(page)).toBe('#x=model&view=space&days=7');
  await openReady(page, '/');
  await page.waitForTimeout(SETTLED);
  expect(page.url()).not.toContain('#');
  expect(problems).toEqual([]);
});

test('データソースを替えると URL の # を書き替え、履歴は増えず、読み込み直すと同じデータソースで開く', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${WITH_SOURCES}/`);
  const length = await page.evaluate(() => history.length);
  const at = (await body(page).getAttribute('data-sources-at'))!.split(';')[1].split(',').map(Number);
  await page.mouse.click(at[0], at[1]);
  await expect(body(page)).toHaveAttribute('data-source', STUB.name);
  await expect(page).toHaveURL(new RegExp(`/#source=${STUB.name}$`));
  expect(await page.evaluate(() => history.length)).toBe(length);

  await page.reload();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-source', STUB.name);
  await expectSlots(page, STUB.slots.x, STUB.slots.y, STUB.slots.color, STUB.slots.size);
  await page.waitForTimeout(SETTLED);
  expect(hash(page)).toBe(`#source=${STUB.name}`);
  expect(problems).toEqual([]);
});

test('再生している間は書かず、止めると時の窓を書き、読み込み直すと同じ窓で開く', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space&play=1');
  await expect(body(page)).toHaveAttribute('data-playing', 'true');
  await page.waitForTimeout(SETTLED);
  expect(hash(page)).toBe('#view=space&play=1');

  await page.locator('#screen').focus();
  await page.keyboard.press('Space');
  await expect(body(page)).toHaveAttribute('data-playing', 'false');
  const stopped = await body(page).getAttribute('data-window');
  expect(stopped).toMatch(/^\S+\/\S+$/);
  // play は書かない（読み込み直すと止まって開く）。
  await expect(page).toHaveURL(/#view=space&window=[^&]+$/);
  const written = decodeURIComponent(hash(page).replace(/^.*window=/, ''));
  expect(Date.parse(written.split('/')[0])).toBe(Date.parse(stopped!.split('/')[0]));

  await page.reload();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-playing', 'false');
  await expect(body(page)).toHaveAttribute('data-window', stopped!);
  expect(problems).toEqual([]);
});

test('時の窓を引いている間は書かず、離すと窓を書く（3D を引く間は下の eye の試験）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/');
  await expect(body(page)).toHaveAttribute('data-window', '');
  // 時の帯（中央の下、高さ 72）の棒の所を、窓の無い所から右へ引く。
  const box = (await page.locator('#screen').boundingBox())!;
  const y = box.y + box.height - 20;
  const from = box.x + 400;
  await page.mouse.move(from, y);
  await page.mouse.down();
  for (let k = 1; k <= 10; k++) await page.mouse.move(from + 20 * k, y);
  await expect(body(page)).not.toHaveAttribute('data-window', '');
  await page.waitForTimeout(SETTLED);
  expect(page.url()).not.toContain('#');
  await page.mouse.up();
  await expect(page).toHaveURL(/#window=[^&]+$/);
  const window = await body(page).getAttribute('data-window');
  expect(decodeURIComponent(hash(page).replace('#window=', ''))).toBe(window);
  expect(problems).toEqual([]);
});

test('空間を引いている間は書かず、離すと目と選んだ点を書き、読み込み直すと同じ目と点で開く', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space');
  await expect(body(page)).toHaveAttribute('data-renderer', 'gpu');
  // 点を選ぶ（いちばん手前の点）。
  await expect(body(page)).toHaveAttribute('data-probe', /^\d+(\.\d+)?,\d+(\.\d+)?$/);
  const [x, y] = (await body(page).getAttribute('data-probe'))!.split(',').map(Number);
  await page.mouse.click(x, y);
  await expect(body(page)).not.toHaveAttribute('data-selected', '');
  await expect(page).toHaveURL(/#view=space&pick=[^&]+$/);
  const eye = await body(page).getAttribute('data-eye');

  // 引いて回し、押したまま待つ: 目は替わるが、URL は書かない。
  const box = (await page.locator('#screen').boundingBox())!;
  const from = { x: box.x + box.width * 0.5, y: box.y + box.height * 0.35 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let k = 1; k <= 8; k++) await page.mouse.move(from.x + 15 * k, from.y + 3 * k);
  await expect(body(page)).not.toHaveAttribute('data-eye', eye!);
  await page.waitForTimeout(SETTLED);
  expect(hash(page)).not.toContain('eye=');
  await page.mouse.up();
  await expect(page).toHaveURL(/#view=space&pick=[^&]+&eye=-?\d+\.\d\d,-?\d+\.\d\d,\d+\.\d\d$/);
  const turned = await body(page).getAttribute('data-eye');
  const selected = await body(page).getAttribute('data-selected');
  expect(hash(page)).toContain(`eye=${turned}`);

  await page.reload();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-eye', turned!);
  await expect(body(page)).toHaveAttribute('data-selected', selected!);
  expect(problems).toEqual([]);
});

test('#sheet=open&sort=model で開くと表を出してモデルの順に並べ、URL はそのまま', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#sheet=open&sort=model');
  await expect(body(page)).toHaveAttribute('data-sheet', 'open');
  await expect(body(page)).toHaveAttribute('data-sort', 'model');
  await page.waitForTimeout(SETTLED);
  expect(hash(page)).toBe('#sheet=open&sort=model');
  expect(problems).toEqual([]);
});
