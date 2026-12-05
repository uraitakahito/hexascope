// 列の用語の項（term）。castlist の翻訳は、設定 HEXASCOPE_CASTLIST_GLOSSARY_URL が在る時だけ、表の列に term を書く。
// 相手は、その設定を書いた hexascope（playwright.config.ts の 5 つ目。解説の URL も書いた物）と、設定の無い hexascope（baseURL）。
// 用語集の道具は起こさない（画面は link を開くだけで、先を読まない）。
import { expect, test } from '@playwright/test';
import { HEXASCOPE, WITH_DOCS, body, collectProblems, openReady } from './helpers';

test('設定が在れば、割り当ての欄の用語の項を data-terms に書く（散布図の既定の大きさは出力トークン）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${WITH_DOCS}/`);
  await expect(body(page)).toHaveAttribute(
    'data-terms',
    'size=http://127.0.0.1:8808/glossary/castlist.output-tokens',
  );
  expect(problems).toEqual([]);
});

test('設定が無ければ、どの欄にも用語の項は無い（data-terms が空）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${HEXASCOPE}/`);
  await expect(body(page)).toHaveAttribute('data-terms', '');
  expect(problems).toEqual([]);
});
