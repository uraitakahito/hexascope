// 外の源の代わり: 受け渡しの frame（hexascope/1）を返す、2 つ目の源（hexascope の設定 HEXASCOPE_SOURCES に e2e の名で書く）。
// 使用量でない形（CI の回: 時刻・repo・分・回の数と、手がかり）。行は、問いの窓 [from, to) の中に置く（to の前の、区切りの
// 揃った 1 時間の枠の中と、その 1 日前・2 日前）。時刻の列の枠は 1 時間・鍵は repo なので、同じ枠・同じ repo の初めの 2 行は
// 1 点にまとまる（5 行・4 点。tests/helpers.ts の STUB）。
// 127.0.0.1:0 で待ち受け、取った port を起きた行（listen=127.0.0.1:<port>）で知らせる（playwright.config.ts の webServer の
// wait が読む。docs-stub.mjs と同じ形）。
import { createServer } from 'node:http';

const HOUR = 60 * 60 * 1000;
const MINUTE = 60 * 1000;

const server = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  const from = url.searchParams.get('from');
  const to = url.searchParams.get('to');
  if (request.method !== 'GET' || url.pathname !== '/' || !from || !to || Number.isNaN(Date.parse(to))) {
    response.writeHead(404);
    response.end();
    return;
  }
  // to の前の、区切りの揃った 1 時間の枠の初め（to より前なので、窓の中）。
  const base = Math.floor(Date.parse(to) / HOUR) * HOUR - HOUR;
  const rows = [
    [base + 5 * MINUTE, 'hexascope', 12.5, 3],
    [base + 20 * MINUTE, 'hexascope', 4.0, 1],
    [base + 30 * MINUTE, 'roster', 30.0, 7],
    [base - 24 * HOUR, 'pagetray', 2.5, 2],
    [base - 48 * HOUR, 'hexascope', 8.0, 4],
  ];
  const body = {
    protocol: 'hexascope/1',
    source: { name: 'e2e', title: { ja: 'CI の回（試験の見本）', en: 'CI runs (test sample)' } },
    from,
    to,
    asOf: new Date().toISOString(),
    fields: [
      { name: 'time', type: 'datetime', role: 'time', bucket: 'PT1H' },
      { name: 'repo', type: 'string', role: 'dimension', key: true, label: { ja: 'repo', en: 'Repo' } },
      { name: 'minutes', type: 'number', role: 'measure', unit: 'min', log: true, label: { ja: '分', en: 'Minutes' } },
      { name: 'runs', type: 'integer', role: 'measure', unit: '{run}', label: { ja: '回', en: 'Runs' } },
    ],
    values: [
      rows.map(([t]) => new Date(t).toISOString()),
      rows.map(([, repo]) => repo),
      rows.map(([, , minutes]) => minutes),
      rows.map(([, , , runs]) => runs),
    ],
    next: null,
    truncated: false,
    hints: {
      defaults: { scatter: { x: 'time', y: 'minutes', color: 'repo', size: 'runs' } },
      primary: 'minutes',
      views: ['scatter', 'space'],
    },
  };
  response.writeHead(200, { 'content-type': 'application/json; charset=utf-8' });
  response.end(JSON.stringify(body));
});
server.listen(0, '127.0.0.1', () => {
  console.log(`frame-stub listen=127.0.0.1:${server.address().port} `);
});
process.on('SIGTERM', () => server.close(() => process.exit(0)));
process.on('SIGINT', () => server.close(() => process.exit(0)));
