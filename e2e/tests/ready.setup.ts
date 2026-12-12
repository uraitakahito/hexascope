// ほかの試験より先に 1 度だけ: 起こした hexascope-server が画面を埋め込んだ物か（/healthz）と、データソースの代わり
// （e2e/frame-stub.mjs の records）の見本の行が、ほかの試験の数える形か（tests/helpers.ts の SAMPLE）を確かめる。
// 見本の行は、frame-stub.mjs が、起きた時の「今」から作る（行とセッションの一覧は、frame-stub.mjs の「見本の行」）。
import { expect, test as setup } from '@playwright/test';
import { DOWN, FRAME_STUB, HEXASCOPE, RECORDS, SAMPLE } from './helpers';

const DAY = 24 * 60 * 60 * 1000;

setup('画面を埋め込んだ hexascope-server が起きていて、見本の行が読める', async ({ request }) => {
  // 画面を埋め込んだ build か（埋め込んでいなければ、どの試験も「画面が起きない」で落ちる。訳をここで言う）。
  for (const base of [HEXASCOPE, DOWN]) {
    const health = await request.get(`${base}/healthz`);
    expect(health.status(), `${base}/healthz`).toBe(200);
    expect((await health.json()).web, 'hexascope-server が画面を埋め込んでいる（先に ci/build-web.sh を流す）').toBe('built');
  }

  // 見本の行は、初めの期間（直近 31 日）に 7 行・セッションは 3 つ（40 日前の行は、窓の外）。hexascope を通しても同じ行。
  const to = new Date();
  const from = new Date(to.getTime() - 31 * DAY);
  const window = `from=${from.toISOString()}&to=${to.toISOString()}`;
  for (const url of [`${FRAME_STUB}/records?${window}`, `${HEXASCOPE}/api/frame?${window}`]) {
    const answer = await request.get(url);
    expect(answer.status(), url).toBe(200);
    const frame = await answer.json();
    expect(frame.source.name, url).toBe(RECORDS);
    const column = (name: string): unknown[] => frame.values[frame.fields.findIndex((f: { name: string }) => f.name === name)];
    expect(column('time'), url).toHaveLength(SAMPLE.month.rows);
    expect(new Set(column('session')).size, url).toBe(3);
    expect(frame.truncated, url).toBe(false);
  }
});
