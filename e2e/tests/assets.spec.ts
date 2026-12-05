// 配る物（画面の file と /api/frame）の答えを、ブラウザの外から見る: 型・CSP・gzip。
import { expect, test } from '@playwright/test';
import { gunzipSync } from 'node:zlib';
import { SAMPLE, HEXASCOPE, raw } from './helpers';

test('wasm は application/wasm で配り、入口の答えの CSP は wasm だけを許す', async () => {
  const wasm = await raw(`${HEXASCOPE}/hexascope_bg.wasm`);
  expect(wasm.status).toBe(200);
  expect(wasm.headers['content-type']).toBe('application/wasm');
  // wasm の頭（`\0asm`）。
  expect(wasm.body.subarray(0, 4)).toEqual(Buffer.from([0x00, 0x61, 0x73, 0x6d]));

  const index = await raw(`${HEXASCOPE}/`);
  expect(index.status).toBe(200);
  expect(index.headers['content-type']).toBe('text/html; charset=utf-8');
  const csp = String(index.headers['content-security-policy']);
  const scripts = csp.split(';').map((part) => part.trim()).find((part) => part.startsWith('script-src '));
  expect(scripts).toBe("script-src 'self' 'wasm-unsafe-eval'");
  expect(csp).toContain("'wasm-unsafe-eval'");
  // JavaScript の eval と、inline の script・style は許さない（`'wasm-unsafe-eval'` は、`'unsafe-eval'` とは別の語）。
  const words = csp.split(/[\s;]+/);
  expect(words).not.toContain("'unsafe-eval'");
  expect(words).not.toContain("'unsafe-inline'");
});

test('画面の file と /api/frame は、gzip を受ける問いに gzip で返す', async () => {
  for (const path of ['/', '/app.css', '/boot.js', '/hexascope.js', '/hexascope_bg.wasm']) {
    const plain = await raw(`${HEXASCOPE}${path}`);
    expect(plain.headers['content-encoding'], path).toBeUndefined();
    const zipped = await raw(`${HEXASCOPE}${path}`, { 'accept-encoding': 'gzip' });
    expect(zipped.status, path).toBe(200);
    expect(zipped.headers['content-encoding'], path).toBe('gzip');
    expect(zipped.headers['content-type'], path).toBe(plain.headers['content-type']);
    // 開くと、縮めない答えと同じ中身。
    expect(gunzipSync(zipped.body).equals(plain.body), path).toBeTruthy();
  }

  const to = new Date();
  const from = new Date(to.getTime() - 31 * 24 * 3_600_000);
  const got = await raw(`${HEXASCOPE}/api/frame?from=${from.toISOString()}&to=${to.toISOString()}`, { 'accept-encoding': 'gzip' });
  expect(got.status).toBe(200);
  expect(got.headers['content-encoding']).toBe('gzip');
  expect(got.headers['content-type']).toBe('application/json');
  const frame = JSON.parse(gunzipSync(got.body).toString());
  expect(frame.protocol).toBe('hexascope/1');
  expect(frame.table).toBe('usage');
  expect(frame.truncated).toBe(false);
  // 列ごとの値（列の名で引く）。
  const column = (name: string): unknown[] => frame.values[frame.fields.findIndex((f: { name: string }) => f.name === name)];
  const names = (name: string) => [...new Set(column(name))].sort();
  expect(column('time')).toHaveLength(SAMPLE.month.rows);
  // 名: 席は 3 つ・モデルは 2 つ。役割は tpm.role、課題は tpm.subject（無ければ tpm.key）、どちらも無ければ「（無し）」。
  expect(names('actor')).toEqual(['other.1', 'se.1', 'tpm.1']);
  expect(names('model')).toEqual(['claude-haiku-5', 'claude-opus-5-5']);
  expect(names('role')).toEqual(['software-engineer', 'tpm', '（無し）']);
  expect(names('key')).toEqual(['t-e2e1', 't-key', '（無し）']);
  expect(names('agent')).toEqual(['Explore', 'main']);
});
  expect(rows.status).toBe(200);
  expect(rows.headers['content-encoding']).toBe('gzip');
  expect(rows.headers['content-type']).toBe('application/json');
  const answer = JSON.parse(gunzipSync(rows.body).toString());
  expect(answer.truncated).toBe(false);
  expect(answer.rows.t).toHaveLength(SAMPLE.month.rows);
  // 名の表: 席は 3 つ・モデルは 2 つ。役割は tpm.role、課題は tpm.subject（無ければ tpm.key）、どちらも無ければ「（無し）」。
  expect([...answer.actors].sort()).toEqual(['other.1', 'se.1', 'tpm.1']);
  expect([...answer.models].sort()).toEqual(['claude-haiku-5', 'claude-opus-5-5']);
  expect([...answer.roles].sort()).toEqual(['software-engineer', 'tpm', '（無し）']);
  expect([...answer.keys].sort()).toEqual(['t-e2e1', 't-key', '（無し）']);
  expect([...answer.agents].sort()).toEqual(['Explore', 'main']);
});
