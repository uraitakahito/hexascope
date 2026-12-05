// castlist に届かない時の画面。相手は、だれも待ち受けていない port に向けて起こした hexascope（playwright.config.ts の 3 つ目）。
import { expect, test } from '@playwright/test';
import { DOWN, body, collectProblems } from './helpers';

test('castlist に届かない時は、初めの読みが 502 で、data-state が error になる', async ({ page }) => {
  const problems = collectProblems(page);
  const rows = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/frame');
  await page.goto(`${DOWN}/`);
  expect((await rows).status()).toBe(502);
  await expect(body(page)).toHaveAttribute('data-state', 'error');
  // 行は 1 つも読めていない。画面（canvas）は起きていて、訳を canvas の中に出す（起こせなかった時の字 #message は出ない）。
  await expect(body(page)).toHaveAttribute('data-rows', '0');
  await expect(body(page)).toHaveAttribute('data-points', '0');
  await expect(body(page)).toHaveAttribute('data-as-of', '');
  await expect(page.locator('canvas#screen')).toBeVisible();
  await expect(page.locator('#message')).toBeHidden();

  // console に出る誤りは、ブラウザが書く「502 の答え」の 1 行だけ（画面の誤りと CSP の違反は無い）。
  expect(problems).toHaveLength(1);
  expect(problems[0]).toMatch(/^console: Failed to load resource: .*502/);
});
