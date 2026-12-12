// データソースの代わり: 受け渡しの frame（hexascope/1）を返すデータソースを 3 つ（hexascope の設定 HEXASCOPE_SOURCES に書く）。
// - 道 /records と /records-configured （データソースの名は records）: 使用量の見本。表は 3 つ（usage が既定の表。?table=usage・
//   ?table=events・?table=work）。列と手がかり（表の一覧 tables・初めの割り当て defaults・主の量 primary・図 views・結び joined の
//   usage-events と usage-work）は、AI の使用量の記録を持つデータソースが frame の口で返す形。行は、起きた時の「今」から 1 度だけ
//   決め（下の「見本の行」）、問いの窓 [from, to) の内の行だけを返す。画面が数える数は tests/helpers.ts の SAMPLE。
//   /records は、用語の項も値からの link も解説も持たない形。/records-configured は、同じ行に、列の用語の項（term）と、課題の列
//   （key）の値からの link（links）と、agent type の解説の結び（hints.explain。docs は環境変数 FRAME_STUB_AGENT_DOCS_URL の字。
//   無ければ書かない）を足した形（これらは hexascope の設定でなく、データソースの frame が持つ）。
// - 道 / （データソースの名は e2e）: 既定の表は、使用量でない形（CI の回: 時刻・repo・分・回の数と、手がかり）。行は、問いの窓
//   [from, to) の中に置く（to の前の、区切りの揃った 1 時間の枠の中と、その 1 日前・2 日前）。時刻の列の枠は 1 時間・鍵は
//   repo なので、同じ枠・同じ repo の初めの 2 行は 1 点にまとまる（5 行・4 点。tests/helpers.ts の STUB）。
//   ?table=usage の表は、課題（entity: issue）を持つ使用量の形（時刻・課題・モデル・額。5 行。課題 A-1 が 2 行・A-2・
//   課題のデータソースに無い B-9・課題の無い行）。
// - 道 /tracker （データソースの名は tracker）: 既定の表は、課題の見積もり（時刻・課題・状態・見積もりの点数。4 行。課題 A-1・A-2・
//   A-3 と、課題の無い行）。手がかりの joined で、自分の表と e2e の usage の表の結び issue-cost（課題で結び、この表の課題を
//   みな残す）を述べる（受け渡しの定め: 結びは、その結びに入る表の frame が述べる）。tests/helpers.ts の JOINED。
// 知らない道・知らない表・読めない from と to は 404。
// 待ち受ける所は、環境変数 FRAME_STUB_LISTEN（<host>:<port>。既定は 127.0.0.1:0）。port が 0 なら空いた port を取り、取った port を
// 起きた行（listen=<host>:<port>）で知らせる（playwright.config.ts の webServer の wait が読む。docs-stub.mjs と同じ形）。
import { createServer } from 'node:http';

const HOUR = 60 * 60 * 1000;
const DAY = 24 * HOUR;
const MINUTE = 60 * 1000;

/** 列ごとの値の配列にする（rows は行の並び）。 */
const columns = (rows, width) => Array.from({ length: width }, (_, c) => rows.map((row) => row[c]));

// ---- records（使用量の見本） ----

/** データソースの名（frame の source.name と、HEXASCOPE_SOURCES に書く名）。 */
const RECORDS = 'records';
/** ラベルの無い値の字。 */
const NO_NAME = '（無し）';
/** agent の無い行（主のやりとり）の字。 */
const MAIN_AGENT = 'main';

// 見本の行の時刻の元。起きた時に 1 度だけ量る（問いごとに量り直すと、試験の途中で UTC の時が替わった時に、読み直した行の時刻が
// 1 時間ずれる）。直近の行は、2 時間前の時（UTC）の内（RECENT がその時の初め）。どの行も「今」より 1 時間半は前。
const START = Date.now();
const hourOf = (ago) => Math.floor((START - ago) / HOUR) * HOUR;
const RECENT = hourOf(2 * HOUR);
const at = (hour, minute) => new Date(hour + minute * MINUTE).toISOString();

// 見本のセッションは 3 つ:
//   se.1     役割 software-engineer・課題 t-e2e1
//   tpm.1    役割 tpm・課題 t-key
//   other.1  役割も課題も無い（「（無し）」）
const SE = { name: 'se.1', id: 'sn-se-1', role: 'software-engineer', key: 't-e2e1' };
const TPM = { name: 'tpm.1', id: 'sn-tpm-1', role: 'tpm', key: 't-key' };
const OTHER = { name: 'other.1', id: 'sn-other-1', role: NO_NAME, key: NO_NAME };

const OPUS = 'claude-opus-5-5';
const HAIKU = 'claude-haiku-5';

// 見本の行（使用量。8 行。モデルは 2 つ）:
//   直近（2 時間前の時（UTC）の内。h = その時の初め）
//     u-se-1        se.1    Opus   main     h+02 分  ┐ 同じセッション・同じ 10 分の枠・同じモデル・同じ agent type。
//     u-se-2        se.1    Opus   main     h+07 分  ┘ 画面で 1 点にまとまる
//     u-se-explore  se.1    Opus   Explore  h+03 分    agent type が違うので、別の点
//     u-se-later    se.1    Opus   main     h+25 分    10 分の枠が違うので、別の点
//     u-tpm-1       tpm.1   Opus   main     h+02 分
//     u-other-1     other.1 Haiku  main     h+02 分
//   10 日前   u-tpm-old    tpm.1   Haiku  main    31 日の内で、7 日の外
//   40 日前   u-other-out  other.1 Haiku  main    31 日の外（初めの画面には出ない）で、90 日の内
// 画面が数える数（tests/helpers.ts の SAMPLE）: 7 日 = 6 行・5 点、31 日 = 7 行・6 点、90 日 = 8 行・7 点。
// 並びは [セッション, モデル, agent（無ければ main）, 時の初め, 分, 額（micro USD）]。
const USAGE = [
  [SE, OPUS, null, RECENT, 2, 1_200_000],
  [SE, OPUS, null, RECENT, 7, 300_000],
  [SE, OPUS, 'Explore', RECENT, 3, 100_000],
  [SE, OPUS, null, RECENT, 25, 500_000],
  [TPM, OPUS, null, RECENT, 2, 2_500_000],
  [OTHER, HAIKU, null, RECENT, 2, 10_000],
  [TPM, HAIKU, null, hourOf(10 * DAY), 2, 40_000],
  [OTHER, HAIKU, null, hourOf(40 * DAY), 2, 20_000],
];

/** micro USD を USD にする。 */
const usd = (micro) => micro / 1_000_000;

/**
 * 使用量の 1 行（値は列の順）。トークンは、入力 10・出力 200 + 分 × 100・cache 読み 3000・cache 書き 400（5 分 0 + 1 時間 400）。
 * 額の内訳は、cache 読みが額の 1/4・cache 書きが 1/2（どちらも切り捨て）・出力が残り・入力が 0（和は額）。
 * 比の列（costPerResponse・totalInputTokensPerRequest）は、束ねる時に分子と分母から出すので、行は値を持たない。
 */
function usageLine([session, model, agent, hour, minute, micro]) {
  const [input, cacheRead, cacheWrite] = [10, 3000, 0 + 400];
  const readCost = Math.floor(micro / 4);
  const writeCost = Math.floor(micro / 2);
  return [
    at(hour, minute),
    model,
    session.role,
    session.key,
    NO_NAME,
    session.name,
    session.id,
    agent ?? MAIN_AGENT,
    usd(micro),
    null,
    usd(readCost),
    usd(writeCost),
    usd(micro - readCost - writeCost),
    usd(0),
    input,
    200 + minute * 100,
    cacheRead,
    cacheWrite,
    1,
    30_000,
    input + cacheRead + cacheWrite,
    null,
  ];
}

// 見本の行（出来事。4 行。どれも直近の時の内）: どのセッションにも entered が 1 つ、se.1 には compacted も。
const EVENTS = [
  [SE, 1, 'entered'],
  [TPM, 1, 'entered'],
  [OTHER, 1, 'entered'],
  [SE, 30, 'compacted'],
];
const eventLine = ([session, minute, type]) => [at(RECENT, minute), session.name, session.id, type, 1];

// 見本の行（仕事。2 行。どれも直近の時の内）: se.1 のレビュー（答え approve・1 回目・先は pr）と、tpm.1 の done。
// 並びは [セッション, 分, 種類, 答え, 回, 先の種類]。
const WORK = [
  [SE, 10, 'review', 'approve', 1, 'pr'],
  [TPM, 40, 'done', null, null, null],
];
function workLine([session, minute, kind, verdict, round, targetKind]) {
  const review = kind === 'review';
  const one = (hit) => (hit ? 1 : 0);
  return [
    at(RECENT, minute),
    session.name,
    session.id,
    NO_NAME,
    session.key,
    kind,
    verdict,
    targetKind,
    1,
    one(review),
    one(review && verdict === 'reject'),
    one(review && verdict === 'concerns'),
    one(kind === 'done'),
    one(kind === 'merged'),
    one(kind === 'incident'),
    review ? (round ?? 0) : 0,
    null,
    null,
  ];
}

const both = (ja, en) => ({ ja, en });
const dimension = (name, more = {}) => ({ name, type: 'string', role: 'dimension', ...more });
/** 数えた数（integer の measure）。 */
const count = (name, unit, more = {}) => ({ name, type: 'integer', role: 'measure', unit, ...more });
/** 額（USD。log）。 */
const money = (name, floor, min, max, more = {}) => ({
  name,
  type: 'number',
  role: 'measure',
  currency: 'USD',
  log: true,
  floor,
  decimals: { min, max },
  ...more,
});
/** 分子 ÷ 分母（束ねた後に、足した分子と分母から出す）。 */
const ratio = (numerator, denominator) => ({ agg: { ratio: [numerator, denominator] } });

const TIME = { name: 'time', type: 'datetime', role: 'time', bucket: 'PT10M' };
/** セッションの id（結ぶ鍵。画面には名の列 session を出すので、隠す）。 */
const SESSION_ID = dimension('sessionId', { key: true, entity: 'session', hidden: true });
const COMPACT_WINDOW = dimension('compactWindow', {
  label: both('圧縮の窓', 'Compact window'),
  description: both('文脈を圧縮する窓の設定。設定の無いセッションは（無し）', 'The window setting for context compaction. （無し） when the session has none'),
});

const USAGE_FIELDS = [
  TIME,
  dimension('model', { key: true }),
  dimension('role'),
  dimension('key'),
  COMPACT_WINDOW,
  dimension('session'),
  SESSION_ID,
  dimension('agent', { key: true }),
  money('cost', 0.001, 2, 4),
  money('costPerResponse', 0.0001, 3, 4, { description: both('金額 ÷ リクエスト数', 'Cost ÷ requests'), ...ratio('cost', 'apiRequestCount') }),
  money('cacheReadCost', 0.000001, 2, 6),
  money('cacheWriteCost', 0.000001, 2, 6),
  money('outputCost', 0.000001, 2, 6),
  money('inputCost', 0.000001, 2, 6),
  count('inputTokens', '{token}', { log: true }),
  count('outputTokens', '{token}', { log: true }),
  count('cacheReadTokens', '{token}', { log: true }),
  count('cacheWriteTokens', '{token}', { log: true }),
  count('apiRequestCount', '{request}', {
    log: true,
    description: both('API リクエストの数（model に送った頼みの数。人のプロンプトの数ではない）', 'Number of API requests sent to the model (not the number of prompts)'),
  }),
  count('peakTotalInputTokens', '{token}', {
    agg: 'max',
    description: both(
      '点の中で最も大きい、1 つの API リクエストの total input tokens（入力 ＋ cache 読み ＋ cache 書き）。足した値ではない',
      'The largest total input tokens of a single API request in the point (input + cache read + cache write). Not a sum',
    ),
  }),
  count('totalInputTokens', '{token}', {
    log: true,
    description: both(
      '点の中の API リクエストの total input tokens（入力 ＋ cache 読み ＋ cache 書き）の和',
      'Sum of total input tokens (input + cache read + cache write) over the API requests in the point',
    ),
  }),
  count('totalInputTokensPerRequest', '{token}', {
    description: both('total input tokens の和 ÷ リクエスト数', 'Sum of total input tokens ÷ requests'),
    ...ratio('totalInputTokens', 'apiRequestCount'),
  }),
];

const EVENT_FIELDS = [
  TIME,
  dimension('session'),
  SESSION_ID,
  dimension('type', {
    key: true,
    label: both('出来事の種類', 'Event type'),
    description: both('セッションの出来事の種類（entered・compacted・cleared・exited・closed など）', 'Kind of session event (entered, compacted, cleared, exited, closed, ...)'),
  }),
  count('events', '{event}', { label: both('出来事の数', 'Events') }),
];

const WORK_FIELDS = [
  TIME,
  dimension('session'),
  SESSION_ID,
  COMPACT_WINDOW,
  dimension('key'),
  dimension('kind', {
    key: true,
    label: both('仕事の種類', 'Work kind'),
    description: both('仕事の出来事の種類（review・done・merged・incident）', 'Kind of work event (review, done, merged, incident)'),
  }),
  dimension('verdict', {
    label: both('レビューの答え', 'Verdict'),
    description: both('レビューの答え（approve・concerns・reject・not-assessed）。レビューでない行は値が無い', 'Review verdict (approve, concerns, reject, not-assessed). Empty for rows that are not reviews'),
  }),
  dimension('targetKind', {
    label: both('先の種類', 'Target kind'),
    description: both('レビューや merge の先の種類（page・pr）。送られた時だけ', 'Kind of the reviewed or merged target (page, pr). Only when sent'),
  }),
  count('work', '{event}', { label: both('仕事の数', 'Work'), description: both('仕事の出来事の数（どの種類も 1 つ）', 'Number of work events (any kind)') }),
  count('reviews', '{review}', { label: both('レビューの数', 'Reviews'), description: both('種類が review の行の数', 'Number of rows of kind review') }),
  count('rejects', '{review}', { label: both('差し戻しの数', 'Rejects'), description: both('答えが reject のレビューの数', 'Number of reviews with verdict reject') }),
  count('concerns', '{review}', { label: both('懸念の数', 'Concerns'), description: both('答えが concerns のレビューの数', 'Number of reviews with verdict concerns') }),
  count('dones', '{event}', { label: both('終えた数', 'Done'), description: both('種類が done の行の数', 'Number of rows of kind done') }),
  count('merges', '{event}', { label: both('merge の数', 'Merges'), description: both('種類が merged の行の数', 'Number of rows of kind merged') }),
  count('incidents', '{incident}', { label: both('件の数', 'Incidents'), description: both('種類が incident の行の数', 'Number of rows of kind incident') }),
  count('rounds', '{round}', {
    label: both('レビューの回の和', 'Review rounds'),
    description: both('レビューの行の round（何回目のレビューか）の和。round の無いレビューは 0', 'Sum of round (which review round) over review rows. 0 for reviews without round'),
  }),
  {
    name: 'rejectRate',
    type: 'number',
    role: 'measure',
    decimals: 2,
    label: both('差し戻しの率', 'Reject rate'),
    description: both('差し戻しの数 ÷ レビューの数（レビューが 0 なら無い）', 'Rejects ÷ reviews (empty when there are no reviews)'),
    ...ratio('rejects', 'reviews'),
  },
  {
    name: 'roundsPerReview',
    type: 'number',
    role: 'measure',
    unit: '{round}',
    decimals: 2,
    label: both('レビュー 1 つあたりの回', 'Rounds per review'),
    description: both('レビューの回の和 ÷ レビューの数（レビューが 0 なら無い）', 'Review rounds ÷ reviews (empty when there are no reviews)'),
    ...ratio('rounds', 'reviews'),
  },
];

/** 使用量と、もう 1 つの表を、セッションで結ぶ見え方（使用量のあるセッションはみな出す。相手の表に行が無くても）。 */
const join = (id, other, ja, en) => ({
  id,
  label: both(ja, en),
  tables: [
    { source: RECORDS, table: 'usage' },
    { source: RECORDS, table: other },
  ],
  on: 'session',
  require: { left: 0 },
});
const USAGE_EVENTS = join('usage-events', 'events', 'セッションごとの使用量と出来事の数', 'Usage and event count by session');
const USAGE_WORK = join('usage-work', 'work', 'セッションごとの使用量と仕事', 'Usage and work by session');

/** 表の名 → 列・行（時刻の順）・手がかり（初めの割り当て・主の量・結び）。初めの表が、table を書かない時の表。 */
const RECORD_TABLES = {
  usage: {
    label: both('使用量', 'Usage'),
    fields: USAGE_FIELDS,
    lines: USAGE.map(usageLine),
    scatter: { x: 'time', y: 'cost', color: 'model', size: 'outputTokens' },
    space: { x: 'model', y: 'role', z: 'outputTokens', color: 'cost', size: 'apiRequestCount' },
    primary: 'cost',
    joined: [USAGE_EVENTS, USAGE_WORK],
  },
  events: {
    label: both('出来事', 'Events'),
    fields: EVENT_FIELDS,
    lines: EVENTS.map(eventLine),
    scatter: { x: 'time', y: 'session', color: 'type', size: 'events' },
    space: { x: 'type', y: 'session', z: 'events', color: 'type', size: 'events' },
    primary: 'events',
    joined: [USAGE_EVENTS],
  },
  work: {
    label: both('仕事', 'Work'),
    fields: WORK_FIELDS,
    lines: WORK.map(workLine),
    scatter: { x: 'time', y: 'session', color: 'kind', size: 'work' },
    space: { x: 'kind', y: 'session', z: 'work', color: 'verdict', size: 'work' },
    primary: 'work',
    joined: [USAGE_WORK],
  },
};

// /records-configured が足す物。行き先（用語集の道具・tracker.example）は起こさない（画面は link を開くだけで、先を読まない）。
/** 用語集の道具の URL。 */
const GLOSSARY = 'http://127.0.0.1:8808';
/** 列の id と、それを説明する用語集の項。列の id で引くので、どの表の列にも当たる。 */
const TERMS = {
  peakTotalInputTokens: 'records.total-input-tokens',
  totalInputTokens: 'records.total-input-tokens',
  totalInputTokensPerRequest: 'records.total-input-tokens',
  apiRequestCount: 'records.api-request',
  inputTokens: 'records.input-tokens',
  cacheReadTokens: 'records.cache-read',
  cacheWriteTokens: 'records.cache-write',
  outputTokens: 'records.output-tokens',
  agent: 'records.agent-type',
  session: 'records.session',
};
/** 列の id と、値からの link。ラベルの無い行の値（「（無し）」）からは、link を出さない。 */
const LINKS = {
  key: [{ url: 'https://tracker.example/tasks/{key}', label: both('課題の記録', 'Task history'), except: [NO_NAME] }],
};
/** 列の記述に、用語の項と値からの link を書く。 */
const mark = (field) => ({
  ...field,
  ...(TERMS[field.name] ? { term: `${GLOSSARY}/glossary/${TERMS[field.name]}` } : {}),
  ...(LINKS[field.name] ? { links: LINKS[field.name] } : {}),
});

/** records の表 `name` の frame（`configured` なら、用語の項・値からの link・解説の結びを足す）。窓 [from, to) の内の行だけ。 */
const records = (name, configured) => ({ from, to }) => {
  const table = RECORD_TABLES[name];
  const lines = table.lines
    .filter(([time]) => Date.parse(time) >= from && Date.parse(time) < to)
    .sort(([a], [b]) => a.localeCompare(b));
  const docs = process.env.FRAME_STUB_AGENT_DOCS_URL;
  return {
    source: { name: RECORDS, title: both('AI の記録（試験の見本）', 'AI records (test sample)') },
    table: name,
    fields: configured ? table.fields.map(mark) : table.fields,
    values: columns(lines, table.fields.length),
    hints: {
      tables: Object.entries(RECORD_TABLES).map(([name, { label }]) => ({ name, label })),
      views: ['scatter', 'space'],
      defaults: { scatter: table.scatter, space: table.space },
      primary: table.primary,
      joined: table.joined,
      // 解説の結びは、使用量の表だけ。
      ...(configured && name === 'usage' && docs ? { explain: { field: 'agent', docs } } : {}),
    },
  };
};
const recordTables = (configured) => ({
  '': records('usage', configured),
  usage: records('usage', configured),
  events: records('events', configured),
  work: records('work', configured),
});

// ---- e2e と tracker ----

/** e2e の既定の表（CI の回）。 */
function runs({ base }) {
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
function usage({ base }) {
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
function issues({ base }) {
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

/** 道と表の名 → 表を作る物（受けるのは、問いの窓の初め from・終わり to と、e2e・tracker の行の元 base。どれもミリ秒）。 */
const TABLES = {
  '/': { '': runs, usage },
  '/tracker': { '': issues },
  '/records': recordTables(false),
  '/records-configured': recordTables(true),
};

const server = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  const from = url.searchParams.get('from');
  const to = url.searchParams.get('to');
  const table = TABLES[url.pathname];
  const name = url.searchParams.get('table') ?? '';
  const make = table && Object.hasOwn(table, name) ? table[name] : undefined;
  if (request.method !== 'GET' || !make || !from || !to || Number.isNaN(Date.parse(from)) || Number.isNaN(Date.parse(to))) {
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
    ...make({ from: Date.parse(from), to: Date.parse(to), base }),
  };
  response.writeHead(200, { 'content-type': 'application/json; charset=utf-8' });
  response.end(JSON.stringify(body));
});

const listen = process.env.FRAME_STUB_LISTEN || '127.0.0.1:0';
const colon = listen.lastIndexOf(':');
const [host, port] = [listen.slice(0, colon), Number(listen.slice(colon + 1))];
if (colon < 1 || !Number.isInteger(port) || port < 0 || port > 65535) {
  console.error(`FRAME_STUB_LISTEN は <host>:<port> の形で書く（${listen}）`);
  process.exit(1);
}
server.listen(port, host, () => {
  console.log(`frame-stub listen=${host}:${server.address().port} `);
});
process.on('SIGTERM', () => server.close(() => process.exit(0)));
process.on('SIGINT', () => server.close(() => process.exit(0)));
