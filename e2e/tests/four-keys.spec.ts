// 課題の点と週の数の行（t-9gxu）を、本物の four-keys（出した版）を相手に、本物のブラウザで見る。
// 見本は、この試験が four-keys の API で置く（castlist の行は tests/seed.setup.ts が置いた物）:
//   repo「e2e/demo」（PutRepo。container の repo。記し始めたのは 2 時間前）
//   release v0.9.0（PutReleases。3 時間前に公開。記し始める前で、起こし直しの記録が無いので、four-keys が推し量りのデプロイにする）
//   変更 #1（PutChanges。branch t-e2e1/h3b → 課題の Key t-e2e1。seed の席 se.1 の課題と結ぶ）
//   デプロイ v1.0.0（PutDeployment。1 時間前。sha は変更 #1 の merge の commit なので、変更のリードタイムが出る）
// 既定の数はデプロイ 2（推し量り 1）、記した物だけならデプロイ 1。
import { expect, test, type APIRequestContext } from '@playwright/test';
import { FOUR_KEYS, WITH_FOUR_KEYS, body, collectProblems } from './helpers';

const MINUTE = 60_000;
const SHA_RELEASE = '0'.repeat(39) + '1';
const SHA_MERGE = '0'.repeat(39) + '2';

async function send(request: APIRequestContext, method: 'post' | 'put', url: string, data: Record<string, unknown>): Promise<void> {
  const response = await request[method](`${FOUR_KEYS}${url}`, { data });
  expect(response.ok(), `${url}: ${response.status()} ${await response.text()}`).toBeTruthy();
}

test.beforeAll(async ({ request }) => {
  const now = Date.now();
  const at = (minutesAgo: number) => new Date(now - minutesAgo * MINUTE).toISOString();
  await send(request, 'put', '/api/repos/e2e/demo', { deployFrom: 'container', image: 'ghcr.io/e2e/demo', recordingSince: at(120) });
  await send(request, 'post', '/api/repos/e2e/demo/releases', {
    releases: [{ tag: 'v0.9.0', sha: SHA_RELEASE, publishedAt: at(180) }],
  });
  await send(request, 'post', '/api/repos/e2e/demo/changes', {
    changes: [
      {
        number: 1,
        title: '週の数の行',
        author: 'e2e',
        isBot: false,
        headRef: 't-e2e1/h3b',
        firstCommitAt: at(100),
        createdAt: at(95),
        mergedAt: at(90),
        mergeSha: SHA_MERGE,
      },
    ],
  });
  await send(request, 'put', '/api/deployments/e2e-1', {
    repo: 'e2e/demo',
    version: 'v1.0.0',
    sha: SHA_MERGE,
    startedAt: at(60),
    source: 'roster',
  });
});

test('#points=issues で、課題の点と週の数の行を出し、課題を押すと callboard の課題の筋への link を持つ', async ({ page }) => {
  const problems = collectProblems(page);
  await page.goto(`${WITH_FOUR_KEYS}/#points=issues`);
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-four-keys', 'ready');
  await expect(body(page)).toHaveAttribute('data-kind', 'issues');
  // 課題の点: 変更と額の両方が在るのは t-e2e1 だけ。
  await expect(body(page)).toHaveAttribute('data-issues', '1');
  // 週の数の行: 31 日の期間は 5 か 6 の ISO の週にまたがる。推し量りのデプロイは v0.9.0 の 1 つ。
  await expect(body(page)).toHaveAttribute('data-weeks', /^[56]$/);
  await expect(body(page)).toHaveAttribute('data-recorded', 'false');
  await expect(body(page)).toHaveAttribute('data-inferred', '1');

  // 課題の点を押すと選び、callboard の課題の筋への link（既定の頭）を持つ。
  await expect(body(page)).toHaveAttribute('data-issue-probe', /^[0-9.]+,[0-9.]+$/);
  const probe = (await body(page).getAttribute('data-issue-probe'))!.split(',').map(Number);
  const box = (await page.locator('canvas').boundingBox())!;
  await page.mouse.click(box.x + probe[0], box.y + probe[1]);
  await expect(body(page)).toHaveAttribute('data-issue', 't-e2e1');
  await expect(body(page)).toHaveAttribute('data-issue-link', 'http://127.0.0.1:8803/messages/tasks/t-e2e1');
  expect(problems).toEqual([]);
});

test('#recorded=1 で、週の数の行を記した物だけで描き（推し量りは 0）、課題の点は替わらない', async ({ page }) => {
  const problems = collectProblems(page);
  await page.goto(`${WITH_FOUR_KEYS}/#points=issues&recorded=1`);
  await expect(body(page)).toHaveAttribute('data-four-keys', 'ready');
  await expect(body(page)).toHaveAttribute('data-recorded', 'true');
  await expect(body(page)).toHaveAttribute('data-weeks', /^[56]$/);
  await expect(body(page)).toHaveAttribute('data-inferred', '0');
  await expect(body(page)).toHaveAttribute('data-issues', '1');
  expect(problems).toEqual([]);
});
