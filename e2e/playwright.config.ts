// 画面のブラウザの試験の設定。出した版の castlist-server と、同じ commit の hexascope-server を、それぞれが自分で取った port
// （127.0.0.1:0）で起こして向ける。
//   HEXASCOPE_E2E_CASTLIST  起こす castlist-server の binary（必ず書く。ci/castlist-binary.sh が、出した版の image から取り出す。
//                            手元では、castlist の同じ版の tag を build した物）
//   HEXASCOPE_E2E_SERVER    起こす hexascope-server の binary（既定は ../target/debug/hexascope-server を cargo build してから）。
//                            画面を埋め込んだ物でなければならない（先に ci/build-web.sh を流す。tests/seed.setup.ts が /healthz で確かめる）
//   HEXASCOPE_E2E_CHANNEL   この機械に入っているブラウザを使う時の名（chrome など）。無ければ Playwright の Chromium
// castlist は一時の DB で起こし、見本の行は tests/seed.setup.ts が castlist の API で置く（ほかの試験より先に 1 度だけ）。
// castlist には、frame の口（GET /api/frames/usage。5.1.0 から）の設定 3 つ（CASTLIST_FRAME_GLOSSARY_URL・CASTLIST_FRAME_LINKS・
// CASTLIST_FRAME_AGENT_DOCS_URL）を、下の「設定した hexascope」と同じ値で渡す（並べ比べ。tests/compare.spec.ts）。
// hexascope は 6 つ起こす: 上の castlist に向けた物（baseURL。agent type の解説の設定も外のデータソースも無い）と、だれも待ち受けていない
// port（127.0.0.1:1）に向けた物（castlist に届かない時の画面を見る。tests/unreachable.spec.ts）と、上の castlist に向け、
// 解説の JSON の URL（docs の代わりの docs-stub.mjs）と用語集の道具の URL と値からの link の型（HEXASCOPE_CASTLIST_LINKS。行き先は
// 起こさない）を設定した物（tests/docs.spec.ts・tests/terms.spec.ts・tests/links.spec.ts）と、上の castlist に向け、外のデータソース
// （frame を返す frame-stub.mjs。名は e2e。前の名 e2e-old を HEXASCOPE_SOURCE_ALIASES に）を HEXASCOPE_SOURCES に書いた物（tests/sources.spec.ts）と、上の castlist に向け、
// frame-stub.mjs の 2 つのデータソース（e2e と tracker。tracker の表が、e2e の usage の表との結びを述べる）を書いた物（tests/joins.spec.ts）と、
// castlist を外のデータソースとして読む物（HEXASCOPE_SOURCES の castlist=…/api/frames/usage。組み込みの翻訳を通らない。tests/compare.spec.ts）。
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
const db = process.env.HEXASCOPE_E2E_DB;
const castlist = process.env.HEXASCOPE_E2E_CASTLIST;
if (!castlist) throw new Error('HEXASCOPE_E2E_CASTLIST に、起こす castlist-server の binary を書く（docs/src/development.md）');
const server = process.env.HEXASCOPE_E2E_SERVER;
const build = server ? `exec "${server}"` : 'cargo build --locked --bin hexascope-server && exec ../target/debug/hexascope-server';

// 値からの link の型（tests/links.spec.ts）。行き先は、どの機械にも無い host（画面は link を開くだけで、先を読まない）。
const LINKS = JSON.stringify({
  key: [{ url: 'https://tracker.example/tasks/{key}', label: { ja: '課題の記録', en: 'Task history' } }],
});
// 用語集の道具の URL（起こさない。画面は link を開くだけ）と、解説の JSON の URL（docs-stub.mjs。port は、起こす時の shell が読む）。
const GLOSSARY = 'http://127.0.0.1:8808';
const AGENT_DOCS = 'http://127.0.0.1:$HEXASCOPE_E2E_DOCS_STUB_PORT/agents.json';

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
      // roster の docs の代わり（agent type の解説の JSON を、GitHub Pages と同じく CORS を許して返す）。castlist に URL を渡すので、先に起こす。
      command: 'exec node docs-stub.mjs',
      wait: listening('hexascope_e2e_docs_stub_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // 前の回の DB を消してから起こす（試験は、いつも空の台帳から始まる）。
      // castlist-server も、取った port を自分で起きた行に出す（2.2.1 から。t-q4kd）。
      // frame の口の設定 3 つは、下の「解説の JSON の URL を設定した hexascope」と同じ値（違えば、並べ比べが落ちる）。
      command: `rm -f "${db}" "${db}-wal" "${db}-shm" && export CASTLIST_FRAME_AGENT_DOCS_URL="${AGENT_DOCS}" && exec "${castlist}"`,
      env: {
        CASTLIST_LISTEN: '127.0.0.1:0',
        CASTLIST_DB: db,
        CASTLIST_FRAME_GLOSSARY_URL: GLOSSARY,
        CASTLIST_FRAME_LINKS: LINKS,
      },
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
      // 解説の JSON の URL を設定した hexascope（CSP の connect-src に、その URL だけが足される）。
      command: `export HEXASCOPE_CASTLIST_URL="http://127.0.0.1:$HEXASCOPE_E2E_CASTLIST_PORT" && export HEXASCOPE_AGENT_DOCS_URL="${AGENT_DOCS}" && export HEXASCOPE_CASTLIST_GLOSSARY_URL="${GLOSSARY}" && export HEXASCOPE_CASTLIST_LINKS='${LINKS}' && ${build}`,
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_docs_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // 外のデータソースの代わり（受け渡しの frame を返す。使用量でない形）。
      command: 'exec node frame-stub.mjs',
      wait: listening('hexascope_e2e_frame_stub_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // 外のデータソース（上の frame-stub。名は e2e）を設定した hexascope（データソースが 2 つなので、画面は左の盤にデータソースの切り替えを出す）。
      // 前の名 e2e-old は、画面が e2e に読み替える（HEXASCOPE_SOURCE_ALIASES）。
      command: `export HEXASCOPE_CASTLIST_URL="http://127.0.0.1:$HEXASCOPE_E2E_CASTLIST_PORT" && export HEXASCOPE_SOURCES="e2e=http://127.0.0.1:$HEXASCOPE_E2E_FRAME_STUB_PORT/" && export HEXASCOPE_SOURCE_ALIASES="e2e-old=e2e" && ${build}`,
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_sources_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // 外のデータソースを 2 つ（上の frame-stub の / が e2e、/tracker が tracker）設定した hexascope（tracker の表が結びを述べるので、
      // 画面は左の盤に点の種類の段を出す。データソースをまたぐ結び）。
      command: `export HEXASCOPE_CASTLIST_URL="http://127.0.0.1:$HEXASCOPE_E2E_CASTLIST_PORT" && export HEXASCOPE_SOURCES="e2e=http://127.0.0.1:$HEXASCOPE_E2E_FRAME_STUB_PORT/,tracker=http://127.0.0.1:$HEXASCOPE_E2E_FRAME_STUB_PORT/tracker" && ${build}`,
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_joins_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
    {
      // castlist を外のデータソースとして読む hexascope（castlist の frame の口に中継する。HEXASCOPE_CASTLIST_URL は書かない）。
      // castlist は Host で名を確かめる（127.0.0.1・localhost だけを通す）ので、送る Host も書く。
      command: `export HEXASCOPE_SOURCES="castlist=http://127.0.0.1:$HEXASCOPE_E2E_CASTLIST_PORT/api/frames/usage" && export HEXASCOPE_SOURCE_HOSTS="castlist=127.0.0.1" && export HEXASCOPE_AGENT_DOCS_URL="${AGENT_DOCS}" && ${build}`,
      env: { HEXASCOPE_LISTEN: '127.0.0.1:0' },
      wait: listening('hexascope_e2e_external_port'),
      timeout: 600_000,
      reuseExistingServer: false,
    },
  ],
});
