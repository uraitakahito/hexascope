// 画面のブラウザの試験の設定。データソースの代わり（frame-stub.mjs。受け渡しの frame を返す）と、同じ commit の hexascope-server を、
// それぞれが自分で取った port（127.0.0.1:0）で起こして向ける。ほかのサービスも DB も要らない。
//   HEXASCOPE_E2E_SERVER    起こす hexascope-server の binary（既定は ../target/debug/hexascope-server を cargo build してから）。
//                            画面を埋め込んだ物でなければならない（先に ci/build-web.sh を流す。tests/ready.setup.ts が /healthz で確かめる）
//   HEXASCOPE_E2E_CHANNEL   この機械に入っているブラウザを使う時の名（chrome など）。無ければ Playwright の Chromium
// 見本の行は、frame-stub.mjs が、起きた時の「今」から作る（道 /records と /records-configured。データソースの名は records。
// 数は tests/helpers.ts の SAMPLE）。
// hexascope は 5 つ起こす。どれも HEXASCOPE_SOURCES の初め（既定のデータソース）が records:
//   - 見本の /records に向けた物（baseURL。データソースは 1 つ。用語の項も値からの link も agent type の解説も無い）
//   - だれも待ち受けていない port（127.0.0.1:1）に向けた物（データソースに届かない時の画面を見る。tests/unreachable.spec.ts）
//   - 見本の /records-configured（列の用語の項・値からの link・解説の結びを frame が持つ。行き先は起こさない）に向け、解説の JSON の
//     URL（docs の代わりの docs-stub.mjs）を HEXASCOPE_AGENT_DOCS_URL に設定した物（tests/docs.spec.ts・tests/terms.spec.ts・
//     tests/links.spec.ts）
//   - records に続けて、使用量でない形のデータソース（frame-stub.mjs の道 /。名は e2e。前の名 e2e-old を HEXASCOPE_SOURCE_ALIASES に）を
//     書いた物（tests/sources.spec.ts）
//   - records に続けて、frame-stub.mjs の 2 つのデータソース（e2e と tracker。tracker の表が、e2e の usage の表との結びを述べる）を
//     書いた物（tests/joins.spec.ts）
import { defineConfig } from '@playwright/test';

// port は、server が 127.0.0.1:0 で待ち受けて自分で取り、起きた行（listen=127.0.0.1:<port>）で知らせる。webServer の wait が
// その行から port を読み、環境変数（名は wait の組の名を大文字にした物）に置く。後に起こす server と、試験を流す worker は、
// その環境変数を読む（webServer は並びの順に 1 つずつ起き、worker はみな起きた後に起きる）。
// 試験の側で空いた port を取って放してから渡すと、渡すまでの間に、ほかの物に同じ port が渡ることがある（t-x36a）。
// port の後に、空白か行の終わりが要る（届きかけの行の頭の数字だけを port と読まないため）。
const listening = (name: string) => ({ stdout: new RegExp(` listen=127\\.0\\.0\\.1:(?<${name}>[1-9][0-9]*)\\s`) });
// だれも待ち受けていない port。番号 1 は、OS が 127.0.0.1:0 で渡す帯の外なので、並ぶ物に取られない（AI-56）。
const nowhere = 'http://127.0.0.1:1';
const server = process.env.HEXASCOPE_E2E_SERVER;
const build = server ? `exec "${server}"` : 'cargo build --locked --bin hexascope-server && exec ../target/debug/hexascope-server';

// 解説の JSON の URL（docs-stub.mjs。port は、起こす時の shell が読む）。
const AGENT_DOCS = 'http://127.0.0.1:$HEXASCOPE_E2E_DOCS_STUB_PORT/agents.json';
// データソースの代わり（frame-stub.mjs）の道の URL（port は、起こす時の shell が読む）。
const stub = (path: string) => `http://127.0.0.1:$HEXASCOPE_E2E_FRAME_STUB_PORT${path}`;
// hexascope-server を起こす命令（HEXASCOPE_SOURCES に、名=URL を並びの順に書く。初めが既定のデータソース）。先に起きた物の port
// （wait が置いた環境変数）は、起こす時の shell が読む。hexascope-server は、取った port を自分で起きた行に出す。
const hexascope = (sources: string[], more: Record<string, string> = {}) =>
  [`export HEXASCOPE_SOURCES="${sources.join(',')}"`, ...Object.entries(more).map(([name, value]) => `export ${name}="${value}"`), build].join(' && ');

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
    { name: 'ready', testMatch: /ready\.setup\.ts/ },
    { name: 'chromium', testMatch: /\.spec\.ts/, dependencies: ['ready'] },
  ],
  webServer: [
    {
      // roster の docs の代わり（agent type の解説の JSON を、GitHub Pages と同じく CORS を許して返す）。データソースの代わりに URL を
      // 渡すので、先に起こす。
      command: 'exec node docs-stub.mjs',
      wait: listening('hexascope_e2e_docs_stub_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // データソースの代わり（受け渡しの frame を返す。使用量の見本の records と、使用量でない形の e2e と、課題の tracker）。
      // /records-configured の frame が述べる解説の JSON の URL は、下の「設定した hexascope」の HEXASCOPE_AGENT_DOCS_URL と同じ値
      // （違えば、画面は解説を取りに行けない。CSP の connect-src）。
      command: `export FRAME_STUB_AGENT_DOCS_URL="${AGENT_DOCS}" && exec node frame-stub.mjs`,
      env: { FRAME_STUB_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_frame_stub_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // 見本を読む hexascope（baseURL。データソースは records の 1 つ）。
      command: hexascope([`records=${stub('/records')}`]),
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_port'),
      // cargo build の分も待つ。
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // データソースに届かない hexascope（/healthz は、呼ぶ先に依らずに答える）。
      command: hexascope([`records=${nowhere}/records`]),
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_down_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // 用語の項・値からの link・解説の結びを持つ見本を読み、解説の JSON の URL を設定した hexascope（CSP の connect-src に、その URL
      // だけが足される）。
      command: hexascope([`records=${stub('/records-configured')}`], { HEXASCOPE_AGENT_DOCS_URL: AGENT_DOCS }),
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_docs_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // データソースを 2 つ（見本の records と、frame-stub の道 / の e2e）設定した hexascope（データソースが 2 つなので、画面は左の盤に
      // データソースの切り替えを出す）。前の名 e2e-old は、画面が e2e に読み替える（HEXASCOPE_SOURCE_ALIASES）。
      command: hexascope([`records=${stub('/records')}`, `e2e=${stub('/')}`], { HEXASCOPE_SOURCE_ALIASES: 'e2e-old=e2e' }),
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_sources_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // データソースを 3 つ（見本の records と、frame-stub の道 / の e2e と、/tracker の tracker）設定した hexascope（tracker の表が
      // 結びを述べるので、画面は左の盤に点の種類の段を出す。データソースをまたぐ結び）。
      command: hexascope([`records=${stub('/records')}`, `e2e=${stub('/')}`, `tracker=${stub('/tracker')}`]),
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_joins_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
  ],
});
