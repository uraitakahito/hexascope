// 時の帯（docs/src/ui.md の「時の帯」）。canvas の中の帯は DOM から引けないので、入口の URL の `#window`・`#play` で開き、
// 再生を止めるのは Space の鍵で見る。
import { expect, test, type Page } from '@playwright/test';
import { OUTSIDE_SEEN, SAMPLE, SPACE_BG, body, collectProblems, colorGap, openReady, probeColor, probeColors } from './helpers';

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
  // 窓の外の点の中心の周り（3×3 の画素）に、灰の画素が在る（地の色ではない。GPU が窓を見なければ、どれも欄の色のまま）。
  // 灰の点は透けるので、点の下に床の格子の線が通ると（見本の行を置いた時刻で、点の散らしが替わる）、中心の 1 画素は線の
  // 色が混ざる。灰に近い画素を 1 つ選んで見る。
  let outside: [number, number, number] = [0, 0, 0];
  await expect
    .poll(
      async () => {
        const colors = await probeColors(page, 'data-probe-outside', 1);
        outside = colors.reduce((a, b) => (colorGap(b, OUTSIDE_SEEN) < colorGap(a, OUTSIDE_SEEN) ? b : a));
        return colorGap(outside, OUTSIDE_SEEN);
      },
      { message: '窓の外の点の周りの画素と、地に描いた灰の差（いちばん小さい物）' },
    )
    .toBeLessThan(12);
  expect(colorGap(outside, SPACE_BG), '窓の外の点の画素と、地の色の差').toBeGreaterThan(30);
  // 窓の内の点の中心の画素は、灰でも地の色でもない。
  const inside = await probeColor(page);
  expect(colorGap(inside, OUTSIDE_SEEN), '窓の内の点の画素と、地に描いた灰の差').toBeGreaterThan(40);
  expect(colorGap(inside, SPACE_BG), '窓の内の点の画素と、地の色の差').toBeGreaterThan(40);
  expect(problems).toEqual([]);
});

test('窓の外の灰の点は、重なった窓の内の点を消さない（GPU の深さ）', async ({ page }) => {
  const problems = collectProblems(page);
  // X・Y はリクエスト数（見本の点はどれも 1 か 2）、Z は出力トークン、大きさは agent type（Explore が大きい）。10 日前の
  // 1 点（u-tpm-old。出力 400）だけが窓の内。上から見下ろすと、Z が目の向きに近くなり、窓の外の大きな灰の点
  // （u-se-explore。出力 500）と、出力 400 の灰の点（u-tpm-1・u-other-1。同じ所）が、窓の内の点に重なる。
  const now = Date.now();
  const window = `${new Date(now - 12 * DAY).toISOString()}/${new Date(now - 5 * DAY).toISOString()}`;
  await openReady(page, `/#view=space&x=turns&y=turns&z=outputTokens&size=agent&window=${window}`);
  await expect(body(page)).toHaveAttribute('data-inside', '1');
  // 下へ引いて、いちばん上から見下ろす向きにする（高さの角は上限で止まる）。
  const box = (await page.locator('#screen').boundingBox())!;
  const [cx, cy] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(cx, cy - 200);
  await page.mouse.down();
  for (let k = 1; k <= 20; k++) await page.mouse.move(cx, cy - 200 + k * 20);
  await page.mouse.up();
  // 窓の内の点の中心は、灰の点に消されず、欄の色が見える（灰の点が深さを書けば、灰か地の色になる）。
  await expect
    .poll(async () => colorGap(await probeColor(page), OUTSIDE_SEEN), { message: '窓の内の点の画素と、地に描いた灰の差' })
    .toBeGreaterThan(40);
  expect(colorGap(await probeColor(page), SPACE_BG), '窓の内の点の画素と、地の色の差').toBeGreaterThan(40);
  expect(problems).toEqual([]);
});
