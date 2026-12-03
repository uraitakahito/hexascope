// 画面のブラウザの試験の設定。出した版の castlist-server・four-keys-server と、同じ commit の hexascope-server を、それぞれが
// 自分で取った port（127.0.0.1:0）で起こして向ける。
//   HEXASCOPE_E2E_CASTLIST  起こす castlist-server の binary（必ず書く。ci/castlist-binary.sh が、出した版の image から取り出す。
//                            手元では、castlist の同じ版の tag を build した物）
//   HEXASCOPE_E2E_FOUR_KEYS 起こす four-keys-server の binary（必ず書く。ci/four-keys-binary.sh が、出した版の image から取り出す。
//                            手元では、four-keys の同じ版の tag を build した物）
//   HEXASCOPE_E2E_SERVER    起こす hexascope-server の binary（既定は ../target/debug/hexascope-server を cargo build してから）。
//                            画面を埋め込んだ物でなければならない（先に ci/build-web.sh を流す。tests/seed.setup.ts が /healthz で確かめる）
//   HEXASCOPE_E2E_CHANNEL   この機械に入っているブラウザを使う時の名（chrome など）。無ければ Playwright の Chromium
// castlist は一時の DB で起こし、見本の行は tests/seed.setup.ts が castlist の API で置く（ほかの試験より先に 1 度だけ）。
// four-keys も一時の DB で起こし、repo・release・変更・デプロイは、試験が four-keys の API で置く（tests/four-keys.spec.ts）。
// hexascope は 4 つ起こす: 上の castlist に向けた物（baseURL。手伝いの種類の解説と four-keys の設定は無い）と、だれも待ち受けて
// いない port（127.0.0.1:1）に向けた物（castlist に届かない時の画面を見る。tests/unreachable.spec.ts）と、上の castlist に向け、
// 解説の JSON の URL（docs の代わりの docs-stub.mjs）を設定した物（tests/docs.spec.ts）と、上の castlist と four-keys に向けた物
// （tests/four-keys.spec.ts。callboard への link の頭は既定）。
import { defineConfig } from '@playwright/test';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// port は、server が 127.0.0.1:0 で待ち受けて自分で取り、起きた行（listen=127.0.0.1:<port>）で知らせる。webServer の wait が
// その行から port を読み、環境変数（名は wait の組の名を大文字にした物）に置く。後に起こす server と、試験を流す worker は、
// その環境変数を読む（webServer は並びの順に 1 つずつ起き、worker はみな起きた後に起きる）。
// 試験の側で空いた port を取って放してから渡すと、渡すまでの間に、ほかの物に同じ port が渡ることがある（t-x36a）。
// port の後に、空白か行の終わりが要る（届きかけの行の頭の数字だけを port と読まないため）。:0 の行（castlist 2.2.0 までが
// 出していた設定の字）には当たらない。
const listening = (name: string) => ({ stdout: new RegExp(` listen=127\\.0\\.0\\.1:(?<${name}>[1-9][0-9]*)\\s`) });
// だれも待ち受けていない port。番号 1 は、OS が 127.0.0.1:0 で渡す帯の外なので、並ぶ物に取られない（AI-56）。
const nowhere = 'http://127.0.0.1:1';
// 設定は、試験を流す worker の中でも読み直される。DB は初めの 1 度だけ決め、環境変数で worker に渡す。
process.env.HEXASCOPE_E2E_DB ??= join(mkdtempSync(join(tmpdir(), 'hexascope-e2e-')), 'castlist.db');
process.env.HEXASCOPE_E2E_FOUR_KEYS_DB ??= join(mkdtempSync(join(tmpdir(), 'hexascope-e2e-four-keys-')), 'four-keys.db');
const db = process.env.HEXASCOPE_E2E_DB;
const fourKeysDb = process.env.HEXASCOPE_E2E_FOUR_KEYS_DB;
const castlist = process.env.HEXASCOPE_E2E_CASTLIST;
if (!castlist) throw new Error('HEXASCOPE_E2E_CASTLIST に、起こす castlist-server の binary を書く（docs/src/development.md）');
const fourKeys = process.env.HEXASCOPE_E2E_FOUR_KEYS;
if (!fourKeys) throw new Error('HEXASCOPE_E2E_FOUR_KEYS に、起こす four-keys-server の binary を書く（docs/src/development.md）');
const server = process.env.HEXASCOPE_E2E_SERVER;
const build = server ? `exec "${server}"` : 'cargo build --locked --bin hexascope-server && exec ../target/debug/hexascope-server';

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
    // main の process で読む時は、まだ port が無い（使うのは、port を受けた後に起きる worker）。
    baseURL: `http://127.0.0.1:${process.env.HEXASCOPE_E2E_PORT}`,
    channel: process.env.HEXASCOPE_E2E_CHANNEL,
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
      // castlist-server も、取った port を自分で起きた行に出す（2.2.1 から。t-q4kd）。
      command: `rm -f "${db}" "${db}-wal" "${db}-shm" && exec "${castlist}"`,
      env: { CASTLIST_LISTEN: '127.0.0.1:0', CASTLIST_DB: db },
      wait: listening('hexascope_e2e_castlist_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // hexascope-server は、取った port を自分で起きた行に出す。先に起きた castlist の port（wait が置いた環境変数）は、
      // 起こす時の shell が読む。
      command: `export HEXASCOPE_CASTLIST_URL="http://127.0.0.1:$HEXASCOPE_E2E_CASTLIST_PORT" && ${build}`,
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_port'),
      // cargo build の分も待つ。
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // castlist に届かない hexascope（/healthz は、呼ぶ先に依らずに答える）。
      command: build,
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0', HEXASCOPE_CASTLIST_URL: nowhere },
      wait: listening('hexascope_e2e_down_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // roster の docs の代わり（手伝いの種類の解説の JSON を、GitHub Pages と同じく CORS を許して返す）。
      command: 'exec node docs-stub.mjs',
      wait: listening('hexascope_e2e_docs_stub_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // 解説の JSON の URL を設定した hexascope（CSP の connect-src に、その URL だけが足される）。
      command: `export HEXASCOPE_CASTLIST_URL="http://127.0.0.1:$HEXASCOPE_E2E_CASTLIST_PORT" && export HEXASCOPE_AGENT_DOCS_URL="http://127.0.0.1:$HEXASCOPE_E2E_DOCS_STUB_PORT/agents.json" && ${build}`,
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_docs_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // 前の回の DB を消してから起こす（試験は、いつも空の記録から始まる）。
      // four-keys-server は、取った port を自分で起きた行に出す（0.1.0 から。`four-keys <版> listen=<所> db=<path>`）。
      command: `rm -f "${fourKeysDb}" "${fourKeysDb}-wal" "${fourKeysDb}-shm" && exec "${fourKeys}"`,
      env: { FOUR_KEYS_LISTEN: '127.0.0.1:0', FOUR_KEYS_DB: fourKeysDb },
      wait: listening('hexascope_e2e_four_keys_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // castlist と four-keys に向けた hexascope（/api/config の fourKeys が真。課題の点と週の数の行を出す）。
      command: `export HEXASCOPE_CASTLIST_URL="http://127.0.0.1:$HEXASCOPE_E2E_CASTLIST_PORT" && export HEXASCOPE_FOUR_KEYS_URL="http://127.0.0.1:$HEXASCOPE_E2E_FOUR_KEYS_PORT" && ${build}`,
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_issues_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
  ],
});
