// 時の帯（docs/src/ui.md の「時の帯」）。canvas の中の帯は DOM から引けないので、入口の URL の `#window`・`#play` で開き、
// 再生を止めるのは Space の鍵で見る。
import { expect, test, type Page } from '@playwright/test';
import { OUTSIDE_SEEN, SAMPLE, SPACE_BG, body, collectProblems, colorGap, openReady, probeColor } from './helpers';

const HOUR = 3_600_000;
const DAY = 24 * HOUR;

const windowOf = (page: Page) => body(page).getAttribute('data-window');

test('#play=1 で開くと再生し、窓が進む。Space で止めると、窓は止まる', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/#view=space&play=1');
  await expect(body(page)).toHaveAttribute('data-playing', 'true');
  // 窓は、期間の初めから 1 日の幅で始まり、時刻（poll に渡す今の時刻）の差で進む。
  const first = await windowOf(page);
  expect(first, 'data-window が在る').toMatch(/^\S+\/\S+$/);
  await expect.poll(() => windowOf(page), { message: '再生している間、data-window が替わる' }).not.toBe(first);

  // 鍵は、canvas に focus が在る時だけ画面に届く。
  await page.locator('#screen').focus();
  await page.keyboard.press('Space');
  await expect(body(page)).toHaveAttribute('data-playing', 'false');
  const stopped = await windowOf(page);
  // 止めた後は、時がたっても窓は動かない（20 秒で期間を渡る速さなら、1 秒で期間の 20 分の 1 進むはず）。
  await page.waitForTimeout(1_000);
  expect(await windowOf(page)).toBe(stopped);
  expect(problems).toEqual([]);
});

test('#window で開くと、窓の外の点は灰で描き、窓の内の点は欄の色で描く（GPU）', async ({ page }) => {
  const problems = collectProblems(page);
  // 直近 3 日の窓: 見本の直近の 5 点は内、10 日前の 1 点（u-tpm-old）は外。終わりは期間の終わりに縮める。
  const now = Date.now();
  const window = `${new Date(now - 3 * DAY).toISOString()}/${new Date(now + HOUR).toISOString()}`;
  await openReady(page, `/#view=space&window=${window}`);
  await expect(body(page)).toHaveAttribute('data-renderer', 'gpu');
  await expect(body(page)).toHaveAttribute('data-window', /^\S+\/\S+$/);
  await expect(body(page)).toHaveAttribute('data-playing', 'false');
  await expect(body(page)).toHaveAttribute('data-inside', String(SAMPLE.month.points - 1));
  // 灰の点も描く（数える）。
  await expect(body(page)).toHaveAttribute('data-drawn', String(SAMPLE.month.points));
  // 窓の外の点の中心の画素は灰（地の色ではない。GPU が窓を見なければ、欄の色のまま）。
  await expect
    .poll(async () => colorGap(await probeColor(page, 'data-probe-outside'), OUTSIDE_SEEN), {
      message: '窓の外の点の画素と、地に描いた灰の差',
    })
    .toBeLessThan(12);
  expect(colorGap(await probeColor(page, 'data-probe-outside'), SPACE_BG), '窓の外の点の画素と、地の色の差').toBeGreaterThan(30);
  // 窓の内の点の中心の画素は、灰でも地の色でもない。
  const inside = await probeColor(page);
  expect(colorGap(inside, OUTSIDE_SEEN), '窓の内の点の画素と、地に描いた灰の差').toBeGreaterThan(40);
  expect(colorGap(inside, SPACE_BG), '窓の内の点の画素と、地の色の差').toBeGreaterThan(40);
  expect(problems).toEqual([]);
});
