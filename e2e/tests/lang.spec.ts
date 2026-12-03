// 画面の言語（docs/src/ui.md の「言語」）。決めは入口の boot.js の 1 か所: URL の #lang があればそれ、無ければブラウザの
// 言語（ja で始まれば日本語、ほかは英語）。画面はそれを <html lang> から読み、data-lang に書く。
// 画面の字は canvas に描くので DOM から読めない。ここでは言語の選びを見る（英語の字のはみ出しは crates/app/tests/english.rs）。
import { expect, test } from '@playwright/test';
import { body, collectProblems, openReady } from './helpers';

const html = (page: import('@playwright/test').Page) => page.locator('html');

test.describe('ブラウザの言語が日本語（ja-JP）', () => {
  test.use({ locale: 'ja-JP' });

  test('#lang が無ければ日本語', async ({ page }) => {
    const problems = collectProblems(page);
    await openReady(page);
    await expect(body(page)).toHaveAttribute('data-lang', 'ja');
    await expect(html(page)).toHaveAttribute('lang', 'ja');
    // 開いただけでは、URL に #lang を足さない。
    expect(new URL(page.url()).hash).toBe('');
    expect(problems).toEqual([]);
  });

  test('#lang=en なら英語（ブラウザの言語より勝つ）', async ({ page }) => {
    await openReady(page, '/#view=space&lang=en');
    await expect(body(page)).toHaveAttribute('data-lang', 'en');
    await expect(html(page)).toHaveAttribute('lang', 'en');
    await expect(body(page)).toHaveAttribute('data-view', 'space');
  });
});

test.describe('ブラウザの言語が英語（en-US）', () => {
  test.use({ locale: 'en-US' });

  test('#lang が無ければ英語', async ({ page }) => {
    const problems = collectProblems(page);
    await openReady(page);
    await expect(body(page)).toHaveAttribute('data-lang', 'en');
    await expect(html(page)).toHaveAttribute('lang', 'en');
    expect(problems).toEqual([]);
  });

  test('#lang=ja なら日本語', async ({ page }) => {
    await openReady(page, '/#lang=ja');
    await expect(body(page)).toHaveAttribute('data-lang', 'ja');
    await expect(html(page)).toHaveAttribute('lang', 'ja');
  });

  // 1 つの試験で # の後ろだけが違う URL を 2 度開くと、ページは読み直されず boot.js が動かないので、試験を分ける。
  test('読めない #lang は読み飛ばし、ブラウザの言語に従う', async ({ page }) => {
    await openReady(page, '/#lang=xx');
    await expect(body(page)).toHaveAttribute('data-lang', 'en');
  });

  test('同じ名が 2 度在れば、後の読める物（読めない物は読み飛ばす）', async ({ page }) => {
    await openReady(page, '/#lang=ja&lang=xx');
    await expect(body(page)).toHaveAttribute('data-lang', 'ja');
  });

  test('画面を起こせない時の字は、選んだ言語で出す', async ({ page }) => {
    await page.route('**/hexascope_bg.wasm', (route) => route.abort());
    await page.goto('/');
    await expect(body(page)).toHaveAttribute('data-state', 'error');
    await expect(page.locator('#message')).toBeVisible();
    await expect(page.locator('#message')).toHaveText(/^Cannot start the screen: /);
    await expect(html(page)).toHaveAttribute('lang', 'en');
  });
});

test.describe('起こせない時の字（日本語）', () => {
  test.use({ locale: 'ja-JP' });

  test('ブラウザの言語が日本語なら、日本語で出す', async ({ page }) => {
    await page.route('**/hexascope_bg.wasm', (route) => route.abort());
    await page.goto('/');
    await expect(body(page)).toHaveAttribute('data-state', 'error');
    await expect(page.locator('#message')).toHaveText(/^画面を起こせません: /);
  });

  test('#lang=en なら、ブラウザの言語が日本語でも英語で出す（決めが 1 つ）', async ({ page }) => {
    await page.route('**/hexascope_bg.wasm', (route) => route.abort());
    await page.goto('/#lang=en');
    await expect(page.locator('#message')).toHaveText(/^Cannot start the screen: /);
  });
});

test('英語で開いた散布図と空間の写しを、成果物に残す（比べはしない。目で見るため）', async ({ page }, testInfo) => {
  for (const view of ['scatter', 'space']) {
    // # の後ろだけが違う URL では読み直されないので、間に空のページを挟む。
    await page.goto('about:blank');
    await openReady(page, `/#view=${view}&lang=en`);
    // ready を書いた枠が描き終わるまで、少し待つ。
    await page.waitForTimeout(500);
    await testInfo.attach(`english-${view}`, { body: await page.screenshot(), contentType: 'image/png' });
  }
});
