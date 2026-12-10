// 見本の行を、castlist の API で置く（ほかの試験より先に 1 度だけ。ブラウザの外から、castlist に直に送る。hexascope は書く道を持たない）。
// セッションは 3 つ:
//   se.1     ラベル tpm.role = software-engineer・tpm.key = t-old・tpm.subject = t-e2e1（課題は tpm.subject の t-e2e1）
//   tpm.1    ラベル tpm.role = tpm・tpm.key = t-key（tpm.subject は無い。課題は tpm.key の t-key）
//   other.1  tpm. のラベルは無い（役割も課題も「（無し）」）
// モデルは 2 つ（claude-opus-5-5・claude-haiku-5）。使用量の行（PutUsage）は 8 つ。時刻は「今」から決める:
//   直近（2 時間前の時（UTC）の内。h = その時の初め）
//     u-se-1        se.1    Opus   main     h+02 分  ┐ 同じセッション・同じ 10 分の枠・同じモデル・同じ agent type。
//     u-se-2        se.1    Opus   main     h+07 分  ┘ 画面で 1 点にまとまる
//     u-se-explore  se.1    Opus   Explore  h+03 分    agent type が違うので、別の点
//     u-se-later    se.1    Opus   main     h+25 分    10 分の枠が違うので、別の点
//     u-tpm-1       tpm.1   Opus   main     h+02 分
//     u-other-1     other.1 Haiku  main     h+02 分
//   10 日前   u-tpm-old    tpm.1   Haiku  main    31 日の内で、7 日の外
//   40 日前   u-other-out  other.1 Haiku  main    31 日の外（初めの画面には出ない）で、90 日の内
// 画面が数える数（helpers.ts の SAMPLE）: 7 日 = 6 行・5 点、31 日 = 7 行・6 点、90 日 = 8 行・7 点。
import { expect, test as setup, type APIRequestContext } from '@playwright/test';
import { CASTLIST, DOWN, HEXASCOPE } from './helpers';

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const now = () => new Date().toISOString();

// 見本の行の時刻の元。file の初めで 1 度だけ量る（行ごとに量り直すと、行を作っている間に UTC の時が替わった時に、
// 「同じ 10 分の枠で 1 点にまとまる」はずの 2 行が、別の時に分かれる）。
const START = Date.now();

async function send(request: APIRequestContext, method: 'post' | 'put', url: string, data: Record<string, unknown>): Promise<void> {
  const response = await request[method](`${CASTLIST}${url}`, { data });
  expect(response.ok(), `${url}: ${response.status()} ${await response.text()}`).toBeTruthy();
}

function session(prefix: string, key: string, labels: Record<string, string>): Record<string, unknown> {
  return {
    issuer: 'tpm',
    kind: 'ai',
    namePrefix: prefix,
    labels: { project: 'hexascope-e2e', ...labels },
    bindings: [{ type: 'claude.session', value: key }],
    sentAt: now(),
  };
}

/**
 * 使用量の 1 行（PutUsage の本文）。区間は、`ago` ミリ秒前の時（UTC）の初めから `minute` 分の 1 点
 * （fromAt と toAt は同じ時刻。castlist は、2 つが同じ UTC の時の内でなければ断る）。
 * どの行も 2 時間より前の時の内なので、「今」より後にならない。
 */
function usage(session: string, model: string, agent: string | undefined, ago: number, minute: number, costMicroUsd: number): Record<string, unknown> {
  const at = new Date(Math.floor((START - ago) / HOUR) * HOUR + minute * 60_000).toISOString();
  const cacheRead = Math.floor(costMicroUsd / 4);
  const cacheWrite = Math.floor(costMicroUsd / 2);
  return {
    issuer: 'tpm',
    by: `claude.session:${session}`,
    model,
    ...(agent ? { agent } : {}),
    speed: 'standard',
    serviceTier: 'standard',
    fromAt: at,
    toAt: at,
    apiRequestCount: 1,
    inputTokens: 10,
    outputTokens: 200 + minute * 100,
    cacheReadTokens: 3000,
    cacheWrite5mTokens: 0,
    cacheWrite1hTokens: 400,
    webSearchRequests: 0,
    webFetchRequests: 0,
    costMicroUsd,
    // 額の内訳（castlist 2.3.0 から。和は costMicroUsd）。無い行は、hexascope が図と表に出さない。
    inputCostMicroUsd: 0,
    outputCostMicroUsd: costMicroUsd - cacheRead - cacheWrite,
    cacheReadCostMicroUsd: cacheRead,
    cacheWrite5mCostMicroUsd: 0,
    cacheWrite1hCostMicroUsd: cacheWrite,
    peakTotalInputTokens: 30_000,
    buckets: [{ bucket: 1, apiRequestCount: 1, costMicroUsd }],
    sentAt: now(),
  };
}

setup('見本の行を置く', async ({ request }) => {
  // 試験が見るのは、build した画面を埋め込んだ hexascope（代わりの物を埋め込んだ server では、画面が起きない）。
  for (const server of [HEXASCOPE, DOWN]) {
    const health = await (await request.get(`${server}/healthz`)).json();
    expect(health.web, '起こした hexascope-server が、画面を埋め込んでいない。ci/build-web.sh を流してから、server を build し直す').toBe('built');
  }

  await send(request, 'post', '/api/sessions', session('se', 's-se', { 'tpm.role': 'software-engineer', 'tpm.key': 't-old', 'tpm.subject': 't-e2e1' }));
  await send(request, 'post', '/api/sessions', session('tpm', 's-tpm', { 'tpm.role': 'tpm', 'tpm.key': 't-key' }));
  await send(request, 'post', '/api/sessions', session('other', 's-other', {}));

  const OPUS = 'claude-opus-5-5';
  const HAIKU = 'claude-haiku-5';
  const recent = 2 * HOUR;
  await send(request, 'put', '/api/usage/u-se-1', usage('s-se', OPUS, undefined, recent, 2, 1_200_000));
  await send(request, 'put', '/api/usage/u-se-2', usage('s-se', OPUS, undefined, recent, 7, 300_000));
  await send(request, 'put', '/api/usage/u-se-explore', usage('s-se', OPUS, 'Explore', recent, 3, 100_000));
  await send(request, 'put', '/api/usage/u-se-later', usage('s-se', OPUS, undefined, recent, 25, 500_000));
  await send(request, 'put', '/api/usage/u-tpm-1', usage('s-tpm', OPUS, undefined, recent, 2, 2_500_000));
  await send(request, 'put', '/api/usage/u-other-1', usage('s-other', HAIKU, undefined, recent, 2, 10_000));
  await send(request, 'put', '/api/usage/u-tpm-old', usage('s-tpm', HAIKU, undefined, 10 * DAY, 2, 40_000));
  await send(request, 'put', '/api/usage/u-other-out', usage('s-other', HAIKU, undefined, 40 * DAY, 2, 20_000));

  // 置けたか（castlist に直に聞く。1 度に聞ける期間は 31 日まで）: 直近 31 日に 7 行・セッションは 3 つ。
  const to = new Date();
  const from = new Date(to.getTime() - 31 * DAY);
  const listed = await (await request.get(`${CASTLIST}/api/usage?from=${from.toISOString()}&to=${to.toISOString()}&maxResults=100`)).json();
  expect(listed.usage).toHaveLength(7);
  expect(listed.sessions.map((s: { name: string }) => s.name).sort()).toEqual(['other.1', 'se.1', 'tpm.1']);
});
