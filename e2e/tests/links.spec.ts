// 値からの link（列の links）。castlist の翻訳は、設定 HEXASCOPE_CASTLIST_LINKS が在る時だけ、課題の列（key）に links を書き、
// 画面は選んだ点の右の盤に、点の値を埋めた link を出す（data-links）。名の無い印「（無し）」の点には出さない。
// 相手は、その設定を書いた hexascope（playwright.config.ts の 5 つ目。用語集の設定も持つ物）と、設定の無い hexascope（baseURL）。
// 行き先（tracker.example）は起こさない（画面は link を開くだけで、先を読まない）。点は、絞りの字でセッションを選び分けてから、
// 空間のいちばん手前の点（data-probe）を押して選ぶ（見本のセッションは tests/seed.setup.ts）。
import { expect, test, type Page } from '@playwright/test';
import { HEXASCOPE, WITH_DOCS, body, collectProblems, openReady } from './helpers';

/** 空間で、絞りの字 `session` に合う点のうち、いちばん手前の点を押して選ぶ。 */
async function choose(page: Page, base: string, session: string): Promise<void> {
  await openReady(page, `${base}/#view=space&filter=${session}`);
  await expect(body(page)).toHaveAttribute('data-probe', /^\d+(\.\d+)?,\d+(\.\d+)?$/);
  const [x, y] = (await body(page).getAttribute('data-probe'))!.split(',').map(Number);
  await page.mouse.click(x, y);
  await expect(body(page)).not.toHaveAttribute('data-selected', '');
}

test('設定が在れば、課題の在る点を選ぶと、課題を埋めた link を data-links に書く', async ({ page }) => {
  const problems = collectProblems(page);
  await choose(page, WITH_DOCS, 'tpm.1');
  await expect(body(page)).toHaveAttribute('data-links', 'key=https://tracker.example/tasks/t-key');
  expect(problems).toEqual([]);
});

test('課題の無い点（other.1。課題は「（無し）」）を選んでも、link は出さない', async ({ page }) => {
  const problems = collectProblems(page);
  await choose(page, WITH_DOCS, 'other.1');
  await expect(body(page)).toHaveAttribute('data-links', '');
  expect(problems).toEqual([]);
});

test('設定が無ければ、課題の在る点を選んでも、data-links は空', async ({ page }) => {
  const problems = collectProblems(page);
  await choose(page, HEXASCOPE, 'tpm.1');
  await expect(body(page)).toHaveAttribute('data-links', '');
  expect(problems).toEqual([]);
});
