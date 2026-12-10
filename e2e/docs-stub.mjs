// roster の docs（GitHub Pages）の代わり: agent type の解説の JSON（/agents.json）を、GitHub Pages と同じく
// access-control-allow-origin: * を付けて返す。127.0.0.1:0 で待ち受け、取った port を起きた行（listen=127.0.0.1:<port>）で知らせる
// （playwright.config.ts の webServer の wait が読む。hexascope-server・castlist-server と同じ形）。
// /hits は、/agents.json を読まれた回数を返す（画面がブラウザから直に読んだことを、試験が確かめる）。
import { createServer } from 'node:http';

let hits = 0;
const server = createServer((request, response) => {
  const { port } = server.address();
  const base = `http://127.0.0.1:${port}`;
  if (request.url === '/agents.json') {
    hits += 1;
    const page = `${base}/agents/`;
    const body = {
      version: 1,
      page,
      agents: [
        { name: 'main', url: `${page}#main`, summary: 'セッションの本体の会話（試験の見本）。' },
        { name: 'Explore', url: `${page}#explore`, summary: '読むだけの探し役（試験の見本）。' },
      ],
    };
    response.writeHead(200, {
      'content-type': 'application/json; charset=utf-8',
      'access-control-allow-origin': '*',
    });
    response.end(JSON.stringify(body));
    return;
  }
  if (request.url === '/hits') {
    response.writeHead(200, { 'content-type': 'text/plain', 'access-control-allow-origin': '*' });
    response.end(String(hits));
    return;
  }
  response.writeHead(404);
  response.end();
});
server.listen(0, '127.0.0.1', () => {
  console.log(`docs-stub listen=127.0.0.1:${server.address().port} `);
});
process.on('SIGTERM', () => server.close(() => process.exit(0)));
process.on('SIGINT', () => server.close(() => process.exit(0)));
