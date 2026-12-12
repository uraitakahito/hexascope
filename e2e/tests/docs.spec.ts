// agent type の解説（roster の docs の agents.json）。hexascope は解説を持たず、画面が設定の URL から直に読む。
// 相手は、解説の JSON の URL（docs の代わりの e2e/docs-stub.mjs）を設定した hexascope（playwright.config.ts の 5 つ目。読む見本の
// frame が、解説を結ぶ列と同じ URL を手がかり explain で述べる。e2e/frame-stub.mjs の道 /records-configured）と、
// 設定の無い hexascope（baseURL）。
import { expect, test } from '@playwright/test';
import { DOCS_STUB, HEXASCOPE, WITH_DOCS, body, collectProblems, openReady } from './helpers';

const hits = async (request: import('@playwright/test').APIRequestContext) =>
  Number(await (await request.get(`${DOCS_STUB}/hits`)).text());

test('設定が在れば、画面は解説の JSON を直に読み（CSP が許す）、data-docs が ready になる', async ({ page, request }) => {
  const problems = collectProblems(page);
  const before = await hits(request);
  const docs = page.waitForResponse((r) => r.url() === `${DOCS_STUB}/agents.json`);
  await openReady(page, `${WITH_DOCS}/#view=space`);
  expect((await docs).status()).toBe(200);
  await expect(body(page)).toHaveAttribute('data-docs', 'ready');
  expect(await hits(request)).toBeGreaterThan(before);

  // 点を選ぶ（右の盤に、agent type の要約と docs への link が出る。字は canvas の中なので、写しで見る）。
  const probe = await body(page).getAttribute('data-probe');
  expect(probe).toMatch(/^\d+(\.\d+)?,\d+(\.\d+)?$/);
  const [x, y] = probe!.split(',').map(Number);
  await page.mouse.click(x, y);
  await expect(body(page)).not.toHaveAttribute('data-selected', '');
  await page.mouse.move(x, y);
  await test.info().attach('docs-space-chosen', { body: await page.screenshot(), contentType: 'image/png' });

  // CSP の違反・画面の誤りは無い。
  expect(problems).toEqual([]);
});

test('入口の CSP は、設定した解説の JSON の URL だけを connect-src に足し、設定が無ければ今のまま', async ({ request }) => {
  const withDocs = (await request.get(`${WITH_DOCS}/`)).headers()['content-security-policy'];
  expect(withDocs).toContain(`connect-src 'self' ${DOCS_STUB}/agents.json;`);
  const plain = (await request.get(`${HEXASCOPE}/`)).headers()['content-security-policy'];
  expect(plain).toContain("connect-src 'self';");
  expect((await (await request.get(`${WITH_DOCS}/api/config`)).json()).agentDocs).toBe(`${DOCS_STUB}/agents.json`);
  expect((await (await request.get(`${HEXASCOPE}/api/config`)).json()).agentDocs).toBeNull();
});

test('設定が無ければ、解説を読まず（data-docs が off）、図は今のまま出る', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, `${HEXASCOPE}/`);
  await expect(body(page)).toHaveAttribute('data-docs', 'off');
  expect(problems).toEqual([]);
});
