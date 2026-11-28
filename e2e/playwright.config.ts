// 画面のブラウザの試験の設定。出した版の castlist-server と、同じ commit の usagescope-server を、空いている port で起こして向ける。
//   USAGESCOPE_E2E_CASTLIST  起こす castlist-server の binary（必ず書く。ci/castlist-binary.sh が、出した版の image から取り出す。
//                            手元では、castlist の同じ版の tag を build した物）
//   USAGESCOPE_E2E_SERVER    起こす usagescope-server の binary（既定は ../target/debug/usagescope-server を cargo build してから）。
//                            画面を埋め込んだ物でなければならない（先に ci/build-web.sh を流す。tests/seed.setup.ts が /healthz で確かめる）
//   USAGESCOPE_E2E_CHANNEL   この機械に入っているブラウザを使う時の名（chrome など）。無ければ Playwright の Chromium
// castlist は一時の DB で起こし、見本の行は tests/seed.setup.ts が castlist の API で置く（ほかの試験より先に 1 度だけ）。
// usagescope は 2 つ起こす: 上の castlist に向けた物（baseURL）と、だれも待ち受けていない port に向けた物
// （castlist に届かない時の画面を見る。tests/unreachable.spec.ts）。
import { defineConfig } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// 設定は、試験を流す worker の中でも読み直される。port と DB は初めの 1 度だけ決め、環境変数で worker に渡す。
const freePort = () =>
  execFileSync(process.execPath, [
    '-e',
    'const s = require("node:net").createServer().listen(0, "127.0.0.1", () => { console.log(s.address().port); s.close(); });',
  ])
    .toString()
    .trim();
process.env.USAGESCOPE_E2E_PORT ??= freePort();
process.env.USAGESCOPE_E2E_CASTLIST_PORT ??= freePort();
process.env.USAGESCOPE_E2E_DOWN_PORT ??= freePort();
// だれも待ち受けていない port（取って、すぐ閉じた物）。
process.env.USAGESCOPE_E2E_CLOSED_PORT ??= freePort();
process.env.USAGESCOPE_E2E_DB ??= join(mkdtempSync(join(tmpdir(), 'usagescope-e2e-')), 'castlist.db');
const port = Number(process.env.USAGESCOPE_E2E_PORT);
const castlistPort = Number(process.env.USAGESCOPE_E2E_CASTLIST_PORT);
const downPort = Number(process.env.USAGESCOPE_E2E_DOWN_PORT);
const closedPort = Number(process.env.USAGESCOPE_E2E_CLOSED_PORT);
const db = process.env.USAGESCOPE_E2E_DB;
const castlist = process.env.USAGESCOPE_E2E_CASTLIST;
if (!castlist) throw new Error('USAGESCOPE_E2E_CASTLIST に、起こす castlist-server の binary を書く（docs/src/development.md）');
const server = process.env.USAGESCOPE_E2E_SERVER;
const build = server ? `exec "${server}"` : 'cargo build --locked --bin usagescope-server && exec ../target/debug/usagescope-server';

export default defineConfig({
  testDir: 'tests',
  // 見本の行を数える試験があるので、1 本ずつ順に流す。
  fullyParallel: false,
  workers: 1,
  // やり直さない（時々落ちる試験を隠さない）。
  retries: 0,
  forbidOnly: !!process.env.CI,
  outputDir: 'test-results',
  // 画面の印（data- の欄）を待つ長さ。既定の 5 秒だと、CI の runner で wasm（8 MB 近い）を読んで起きるまでの余裕が小さい。
  expect: { timeout: 15_000 },
  reporter: process.env.CI ? [['list'], ['html', { open: 'never', outputFolder: 'playwright-report' }]] : 'list',
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    channel: process.env.USAGESCOPE_E2E_CHANNEL,
    timezoneId: 'Asia/Tokyo',
    locale: 'ja-JP',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [
    { name: 'seed', testMatch: /seed\.setup\.ts/ },
    { name: 'chromium', testMatch: /\.spec\.ts/, dependencies: ['seed'] },
  ],
  webServer: [
    {
      // 前の回の DB を消してから起こす（試験は、いつも空の台帳から始まる）。
      command: `rm -f "${db}" "${db}-wal" "${db}-shm" && exec "${castlist}"`,
      env: { CASTLIST_LISTEN: `127.0.0.1:${castlistPort}`, CASTLIST_DB: db },
      url: `http://127.0.0.1:${castlistPort}/healthz`,
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      command: build,
      env: { USAGESCOPE_LISTEN: `127.0.0.1:${port}`, USAGESCOPE_CASTLIST_URL: `http://127.0.0.1:${castlistPort}` },
      url: `http://127.0.0.1:${port}/healthz`,
      // cargo build の分も待つ。
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // castlist に届かない usagescope（/healthz は、呼ぶ先に依らずに答える）。
      command: build,
      env: { USAGESCOPE_LISTEN: `127.0.0.1:${downPort}`, USAGESCOPE_CASTLIST_URL: `http://127.0.0.1:${closedPort}` },
      url: `http://127.0.0.1:${downPort}/healthz`,
      timeout: 600_000,
      reuseExistingServer: false,
    },
  ],
});
