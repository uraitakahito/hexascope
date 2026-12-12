// 並べ比べ（HEXASCOPE-9）。組み込みの翻訳（HEXASCOPE_CASTLIST_URL）と、castlist が自分で返す frame を中継する外の道
// （HEXASCOPE_SOURCES の castlist=…/api/frames/usage）が、同じ frame を返すかを、比べる道具（ci/compare-frames.sh）で見る。
// 相手は、本物の castlist（frame の口の設定 3 つを、設定した hexascope と同じ値で渡してある。playwright.config.ts）に向けた 3 つの
// hexascope: 設定した組み込み（WITH_DOCS）・設定の無い組み込み（HEXASCOPE）・外の道（EXTERNAL）。
// 道具の比べ方（順・asOf・hints.tables・途中までの答え）は、決まった frame を返す代わりの server で見る。ブラウザは使わない。
import { expect, test, type APIRequestContext } from '@playwright/test';
import { execFile } from 'node:child_process';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { fileURLToPath } from 'node:url';
import { CASTLIST, DOWN, EXTERNAL, HEXASCOPE, WITH_DOCS } from './helpers';

const SCRIPT = fileURLToPath(new URL('../../ci/compare-frames.sh', import.meta.url));

/** 道具を流す。終わり方（exit）と、出した字を返す。 */
function compare(base: string, other: string, env: Record<string, string> = {}): Promise<{ code: number; out: string }> {
  return new Promise((resolve) => {
    execFile(SCRIPT, [base, other], { env: { ...process.env, ...env }, maxBuffer: 16 * 1024 * 1024 }, (error, stdout, stderr) => {
      const code = error ? (typeof error.code === 'number' ? error.code : -1) : 0;
      resolve({ code, out: `${stdout}${stderr}` });
    });
  });
}

/** 窓の終わりを「今」の少し後にする（見本の出来事と仕事の行は、「今」受けた物。既定の終わり（1 時間前の正時）には入らない）。 */
const soon = () => new Date(Math.floor(Date.now() / 1000) * 1000 + 60_000).toISOString().replace('.000Z', 'Z');

type Frame = Record<string, unknown>;
type Row = unknown[];

/** frame の行（frame は値を列ごとに持つ。行ごとの並びに直す）。 */
const rowsOf = (frame: Frame): Row[] => {
  const values = frame.values as unknown[][];
  return (values[0] ?? []).map((_, row) => values.map((column) => column[row]));
};

/** 行を入れ替えた frame。 */
const withRows = (frame: Frame, rows: Row[]): Frame => ({
  ...frame,
  values: (frame.fields as unknown[]).map((_, column) => rows.map((row) => row[column])),
});

/** 決まった frame（聞かれた表と期間を写す。3 行）。 */
const sample = (table: string, from: string, to: string): Frame => ({
  protocol: 'hexascope/1',
  source: { name: 'castlist', title: { ja: 'AI の記録', en: 'AI records' } },
  table,
  from,
  to,
  asOf: '2026-12-12T00:00:00.000Z',
  fields: [
    { name: 'time', type: 'datetime', role: 'time', label: { ja: '時刻', en: 'Time' } },
    { name: 'cost', type: 'number', role: 'measure', label: { ja: '額', en: 'Cost' }, currency: 'USD', agg: 'sum' },
  ],
  values: [
    ['2026-12-11T01:00:00.000Z', '2026-12-11T02:00:00.000Z', '2026-12-11T03:00:00.000Z'],
    [1, 2, 3],
  ],
  next: null,
  truncated: false,
  hints: { defaults: { scatter: { x: 'time', y: 'cost' } } },
});

/** 決まった frame を返す代わりの hexascope（`change` が、返す前の frame を書き替える）。聞かれた問いを `asked` に残す。 */
async function stub(change: (frame: Frame) => Frame = (frame) => frame): Promise<{ url: string; asked: URLSearchParams[]; close: () => Promise<void> }> {
  const asked: URLSearchParams[] = [];
  const server: Server = createServer((request, response) => {
    const query = new URL(request.url ?? '/', 'http://stub').searchParams;
    asked.push(query);
    const frame = change(sample(query.get('table') ?? 'usage', query.get('from') ?? '', query.get('to') ?? ''));
    response.writeHead(200, { 'Content-Type': 'application/json' });
    response.end(JSON.stringify(frame));
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address() as AddressInfo;
  return { url: `http://127.0.0.1:${port}`, asked, close: () => new Promise((resolve) => server.close(() => resolve())) };
}

/** 2 つの代わりの server（基準はそのまま、比べる側は `change` で書き替えた物）で道具を流す。 */
async function compareStubs(change: (frame: Frame) => Frame): Promise<{ code: number; out: string }> {
  const base = await stub();
  const other = await stub(change);
  try {
    return await compare(base.url, other.url);
  } finally {
    await base.close();
    await other.close();
  }
}

/**
 * 出来事と仕事の出来事を 2 行ずつ置く（表 events・work の行。見本の行（seed.setup.ts）には無い）。
 * 時刻は「今」の 1 分前（どの窓にも入る）。同じ id の 2 度目（試験の流し直し。本文の時刻が違うので 409）は、前の行が在るので通す。
 */
async function putRows(request: APIRequestContext): Promise<void> {
  const at = new Date(Date.now() - 60_000).toISOString();
  const events: [string, Record<string, unknown>][] = [
    ['e-compare-unreadable', { by: 'claude.session:s-se', type: 'model_unreadable', detail: { reason: 'compare' } }],
    ['e-compare-unreadable-2', { by: 'claude.session:s-other', type: 'model_unreadable' }],
  ];
  for (const [id, body] of events) {
    const response = await request.put(`${CASTLIST}/api/events/${id}`, { data: { issuer: 'tpm', sentAt: at, ...body } });
    expect([200, 201, 409], `${id}: ${response.status()} ${await response.text()}`).toContain(response.status());
  }
  const rows: [string, Record<string, unknown>][] = [
    ['w-compare-review', { by: 'claude.session:s-se', kind: 'review', key: 't-e2e1', verdict: 'approve', round: 1, target: 'https://tracker.example/pull/1', targetKind: 'pr' }],
    ['w-compare-done', { by: 'claude.session:s-tpm', kind: 'done', key: 't-key' }],
  ];
  for (const [id, body] of rows) {
    const response = await request.put(`${CASTLIST}/api/work/${id}`, { data: { issuer: 'tpm', occurredAt: at, sentAt: at, ...body } });
    expect([200, 201, 409], `${id}: ${response.status()} ${await response.text()}`).toContain(response.status());
  }
}

test.describe('本物の castlist を相手に', () => {
  test.beforeAll(async ({ request }) => {
    await putRows(request);
  });

  test('設定をそろえた組み込みの翻訳と外の道は、3 つの表 × 3 つの窓で、source の有る問いも無い問いも、同じ frame を返す', async () => {
    const { code, out } = await compare(WITH_DOCS, EXTERNAL, { COMPARE_TO: soon() });
    expect(out).toContain('問い 18 個のうち、違う 0 個・読めない 0 個');
    expect(code, out).toBe(0);
    // 空の表どうしを比べたのではない（見本の使用量は 1 日に 6 行・31 日に 7 行・366 日に 8 行、仕事の行は 2 行）。
    expect(out).toContain('同じ: source=castlist table=usage 1 日（6 行）');
    expect(out).toContain('同じ: source=castlist table=usage 31 日（7 行）');
    expect(out).toContain('同じ: source 無し table=usage 366 日（8 行）');
    expect(out).toContain('同じ: source=castlist table=work 1 日（2 行）');
    expect(out).toMatch(/^同じ: source=castlist table=events 1 日（[1-9]\d* 行）$/m);
  });

  test('設定の無い組み込みの翻訳とは、term と links の違いを出して、1 で終わる（見張りが、設定のずれに当たる）', async () => {
    const { code, out } = await compare(HEXASCOPE, EXTERNAL, { COMPARE_TO: soon() });
    expect(code, out).toBe(1);
    expect(out).toMatch(/^違う: source=castlist table=usage 1 日/m);
    expect(out).toMatch(/違う: fields\.\d+\.term/);
    expect(out).toMatch(/違う: fields\.\d+\.links/);
    expect(out).toMatch(/違う [1-9]\d* 個・読めない 0 個/);
  });

  test('読めない相手（castlist に届かない hexascope）は、訳を出して、2 で終わる', async () => {
    const { code, out } = await compare(DOWN, EXTERNAL, { COMPARE_TO: soon() });
    expect(code, out).toBe(2);
    expect(out).toContain('NG: 502 を返した');
    expect(out).toContain('違う 0 個・読めない 18 個');
  });
});

test.describe('比べ方', () => {
  test('窓の終わりの既定は 1 時間前の正時で、表 3 つ × 窓 3 つ（1 日・31 日・366 日）を、source の有る問いと無い問いで聞く', async () => {
    const base = await stub();
    const other = await stub();
    try {
      const { code, out } = await compare(base.url, other.url);
      expect(code, out).toBe(0);
    } finally {
      await base.close();
      await other.close();
    }
    for (const asked of [base.asked, other.asked]) {
      expect(asked).toHaveLength(18);
      const end = new Set(asked.map((query) => query.get('to')));
      expect([...end]).toHaveLength(1);
      const to = Date.parse([...end][0]!);
      expect(to % 3_600_000).toBe(0);
      expect(Date.now() - to).toBeGreaterThanOrEqual(3_600_000);
      expect(Date.now() - to).toBeLessThan(2 * 3_600_000 + 60_000);
      const kinds = asked.map((query) => `${query.get('source') ?? '-'} ${query.get('table')} ${(to - Date.parse(query.get('from')!)) / 86_400_000}`);
      expect(kinds.sort()).toEqual(
        ['castlist', '-'].flatMap((source) => ['usage', 'events', 'work'].flatMap((table) => [1, 31, 366].map((days) => `${source} ${table} ${days}`))).sort(),
      );
    }
  });

  test('asOf・行の順・hints.tables（聞いた表の名が在る）だけの違いは、同じとする', async () => {
    const { code, out } = await compareStubs((frame) => ({
      ...withRows(frame, rowsOf(frame).reverse()),
      asOf: '2026-12-12T09:00:00.000Z',
      hints: { ...(frame.hints as object), tables: ['usage', 'events', 'work'].map((name) => ({ name, label: { ja: name } })) },
    }));
    expect(code, out).toBe(0);
    expect(out).toContain('違う 0 個・読めない 0 個');
  });

  test('列の記述の違いは、違う所を出して 1 で終わる', async () => {
    const { code, out } = await compareStubs((frame) => {
      const fields = structuredClone(frame.fields) as { label: { ja: string } }[];
      fields[1].label.ja = '値段';
      return { ...frame, fields };
    });
    expect(code, out).toBe(1);
    expect(out).toContain('違う: fields.1.label.ja: 基準 "額" / 比べる側 "値段"');
    expect(out).toContain('違う 18 個・読めない 0 個');
  });

  test('行の違い（値の違い・行の不足）は、片方だけに在る行を出して 1 で終わる', async () => {
    const changed = await compareStubs((frame) => withRows(frame, [...rowsOf(frame).slice(0, 2), ['2026-12-11T03:00:00.000Z', 4]]));
    expect(changed.code, changed.out).toBe(1);
    expect(changed.out).toContain('違う: 基準だけに在る行: ["2026-12-11T03:00:00.000Z",3]');
    expect(changed.out).toContain('違う: 比べる側だけに在る行: ["2026-12-11T03:00:00.000Z",4]');

    const short = await compareStubs((frame) => withRows(frame, rowsOf(frame).slice(0, 2)));
    expect(short.code, short.out).toBe(1);
    expect(short.out).toContain('違う: 行の数: 基準 3 / 比べる側 2');
  });

  test('途中までの答え（truncated）は、読めた行がみな相手に在れば同じとし、そう比べたと出す', async () => {
    const { code, out } = await compareStubs((frame) => ({
      ...withRows(frame, rowsOf(frame).slice(0, 2)),
      next: 'page-2',
      truncated: true,
      truncatedBy: 'size',
    }));
    expect(code, out).toBe(0);
    expect(out).toContain('注: 途中までの答えが在る（基準 全部 3 行 / 比べる側 途中まで（size） 2 行）');
  });

  test('途中までの答えでも、相手に無い行が在れば違いとし、1 行も読めていなければ違いとする', async () => {
    const extra = await compareStubs((frame) => ({
      ...withRows(frame, [rowsOf(frame)[0], ['2026-12-11T09:00:00.000Z', 9]]),
      truncated: true,
      truncatedBy: 'size',
    }));
    expect(extra.code, extra.out).toBe(1);
    expect(extra.out).toContain('違う: 比べる側だけに在る行: ["2026-12-11T09:00:00.000Z",9]');

    const empty = await compareStubs((frame) => ({ ...withRows(frame, []), truncated: true, truncatedBy: 'time' }));
    expect(empty.code, empty.out).toBe(1);
    expect(empty.out).toContain('違う: 比べる側は、途中までで 1 行も読めていない');
  });

  test('途中までの側の行が、全部読めた側より多くても、全部読めた側に無い行は違いとする', async () => {
    // 全部読めた側（基準の 3 行）は窓の行をみな持つので、途中までの側の行は、みな基準に在るはず。
    const { code, out } = await compareStubs((frame) => ({
      ...withRows(frame, [...rowsOf(frame), ['2026-12-11T08:00:00.000Z', 8], ['2026-12-11T09:00:00.000Z', 9]]),
      next: 'page-2',
      truncated: true,
      truncatedBy: 'size',
    }));
    expect(code, out).toBe(1);
    expect(out).toContain('注: 途中までの答えが在る（基準 全部 3 行 / 比べる側 途中まで（size） 5 行）');
    expect(out).toContain('違う: 比べる側だけに在る行: ["2026-12-11T08:00:00.000Z",8]');
    expect(out).toContain('違う: 比べる側だけに在る行: ["2026-12-11T09:00:00.000Z",9]');
    expect(out).toContain('違う 18 個・読めない 0 個');
  });

  test('hints.tables に、聞いた表の名が無ければ、違いとする', async () => {
    const { code, out } = await compareStubs((frame) => ({ ...frame, hints: { ...(frame.hints as object), tables: [{ name: 'usage', label: { ja: '使用量' } }] } }));
    expect(code, out).toBe(1);
    expect(out).toContain('違う: 比べる側の hints.tables に、聞いた表 events が無い: usage');
    // 表 usage の問い（6 個）は同じ。
    expect(out).toContain('違う 12 個・読めない 0 個');
  });
});
