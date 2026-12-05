// 外のデータソースの代わり: 受け渡しの frame（hexascope/1）を返すデータソースを 2 つ（hexascope の設定 HEXASCOPE_SOURCES に書く）。
// - 道 / （データソースの名は e2e）: 既定の表は、使用量でない形（CI の回: 時刻・repo・分・回の数と、手がかり）。行は、問いの窓
//   [from, to) の中に置く（to の前の、区切りの揃った 1 時間の枠の中と、その 1 日前・2 日前）。時刻の列の枠は 1 時間・鍵は
//   repo なので、同じ枠・同じ repo の初めの 2 行は 1 点にまとまる（5 行・4 点。tests/helpers.ts の STUB）。
//   ?table=usage の表は、課題（entity: issue）を持つ使用量の形（時刻・課題・モデル・額。5 行。課題 A-1 が 2 行・A-2・
//   課題のデータソースに無い B-9・課題の無い行）。
// - 道 /tracker （データソースの名は tracker）: 既定の表は、課題の見積もり（時刻・課題・状態・見積もりの点数。4 行。課題 A-1・A-2・
//   A-3 と、課題の無い行）。手がかりの joined で、自分の表と e2e の usage の表の結び issue-cost（課題で結び、この表の課題を
//   みな残す）を述べる（受け渡しの定め: 結びは、その結びに入る表の frame が述べる）。tests/helpers.ts の JOINED。
// 知らない道・知らない表は 404。
// 127.0.0.1:0 で待ち受け、取った port を起きた行（listen=127.0.0.1:<port>）で知らせる（playwright.config.ts の webServer の
// wait が読む。docs-stub.mjs と同じ形）。
import { createServer } from 'node:http';

const HOUR = 60 * 60 * 1000;
const MINUTE = 60 * 1000;

/** 列ごとの値の配列にする（rows は行の並び）。 */
const columns = (rows, width) => Array.from({ length: width }, (_, c) => rows.map((row) => row[c]));

/** e2e の既定の表（CI の回）。 */
function runs(base) {
  const rows = [
    [base + 5 * MINUTE, 'hexascope', 12.5, 3],
    [base + 20 * MINUTE, 'hexascope', 4.0, 1],
    [base + 30 * MINUTE, 'roster', 30.0, 7],
    [base - 24 * HOUR, 'pagetray', 2.5, 2],
    [base - 48 * HOUR, 'hexascope', 8.0, 4],
  ].map(([t, ...rest]) => [new Date(t).toISOString(), ...rest]);
  return {
    source: { name: 'e2e', title: { ja: 'CI の回（試験の見本）', en: 'CI runs (test sample)' } },
    fields: [
      { name: 'time', type: 'datetime', role: 'time', bucket: 'PT1H' },
      { name: 'repo', type: 'string', role: 'dimension', key: true, label: { ja: 'repo', en: 'Repo' } },
      { name: 'minutes', type: 'number', role: 'measure', unit: 'min', log: true, label: { ja: '分', en: 'Minutes' } },
      { name: 'runs', type: 'integer', role: 'measure', unit: '{run}', label: { ja: '回', en: 'Runs' } },
    ],
    values: columns(rows, 4),
    hints: {
      defaults: { scatter: { x: 'time', y: 'minutes', color: 'repo', size: 'runs' } },
      primary: 'minutes',
      views: ['scatter', 'space'],
    },
  };
}

/** e2e の usage の表（課題を持つ使用量の形）。 */
function usage(base) {
  const rows = [
    [base + 5 * MINUTE, 'A-1', 'claude-opus-5-5', 1.5],
    [base + 10 * MINUTE, 'A-1', 'claude-haiku-5-5', 0.5],
    [base + 15 * MINUTE, 'A-2', 'claude-opus-5-5', 2.0],
    [base + 20 * MINUTE, 'B-9', 'claude-opus-5-5', 4.0],
    [base + 25 * MINUTE, null, 'claude-haiku-5-5', 0.25],
  ].map(([t, ...rest]) => [new Date(t).toISOString(), ...rest]);
  return {
    source: { name: 'e2e', title: { ja: 'AI の額（試験の見本）', en: 'AI cost (test sample)' } },
    table: 'usage',
    fields: [
      { name: 'time', type: 'datetime', role: 'time' },
      { name: 'issue', type: 'string', role: 'dimension', entity: 'issue', label: { ja: '課題', en: 'Issue' } },
      { name: 'model', type: 'string', role: 'dimension', label: { ja: 'モデル', en: 'Model' } },
      { name: 'cost', type: 'number', role: 'measure', currency: 'USD', decimals: 2, label: { ja: '額', en: 'Cost' } },
    ],
    values: columns(rows, 4),
    hints: { primary: 'cost' },
  };
}

/** tracker の既定の表（課題の見積もり）。 */
function issues(base) {
  const rows = [
    [base - 72 * HOUR, 'A-1', 'open', 3],
    [base - 48 * HOUR, 'A-2', 'done', 5],
    [base - 24 * HOUR, 'A-3', 'open', 2],
    [base, null, 'open', 1],
  ].map(([t, ...rest]) => [new Date(t).toISOString(), ...rest]);
  return {
    source: { name: 'tracker', title: { ja: '課題（試験の見本）', en: 'Issues (test sample)' } },
    fields: [
      { name: 'time', type: 'datetime', role: 'time', label: { ja: '更新した時刻', en: 'Updated at' } },
      { name: 'issue', type: 'string', role: 'dimension', key: true, entity: 'issue', label: { ja: '課題', en: 'Issue' } },
      { name: 'status', type: 'string', role: 'dimension', label: { ja: '状態', en: 'Status' } },
      { name: 'points', type: 'integer', role: 'measure', unit: '{point}', label: { ja: '見積もりの点数', en: 'Story points' } },
    ],
    values: columns(rows, 4),
    hints: {
      primary: 'points',
      joined: [
        {
          id: 'issue-cost',
          label: { ja: '課題ごとの見積もりと額', en: 'Estimates and cost by issue' },
          tables: [{ source: 'tracker' }, { source: 'e2e', table: 'usage' }],
          on: 'issue',
          require: { left: 0 },
        },
      ],
    },
  };
}

/** 道と表の名 → 表を作る物。 */
const TABLES = {
  '/': { '': runs, usage },
  '/tracker': { '': issues },
};

const server = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  const from = url.searchParams.get('from');
  const to = url.searchParams.get('to');
  const make = TABLES[url.pathname]?.[url.searchParams.get('table') ?? ''];
  if (request.method !== 'GET' || !make || !from || !to || Number.isNaN(Date.parse(to))) {
    response.writeHead(404);
    response.end();
    return;
  }
  // to の前の、区切りの揃った 1 時間の枠の初め（to より前なので、窓の中）。
  const base = Math.floor(Date.parse(to) / HOUR) * HOUR - HOUR;
  const body = {
    protocol: 'hexascope/1',
    from,
    to,
    asOf: new Date().toISOString(),
    next: null,
    truncated: false,
    ...make(base),
  };
  response.writeHead(200, { 'content-type': 'application/json; charset=utf-8' });
  response.end(JSON.stringify(body));
});
server.listen(0, '127.0.0.1', () => {
  console.log(`frame-stub listen=127.0.0.1:${server.address().port} `);
});
process.on('SIGTERM', () => server.close(() => process.exit(0)));
process.on('SIGINT', () => server.close(() => process.exit(0)));
