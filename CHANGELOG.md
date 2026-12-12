# 変えたこと

版ごとに、画面と、呼ぶ先（castlist。0.16.1 までは four-keys も）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。

## 0.32.0

組み込みの castlist の翻訳を外し、データをみなデータソース（受け渡しの形 `hexascope/1` の frame を返す口）から読むようにした版。hexascope は、初めから持つデータソースも、列の意味も持たない。castlist も、castlist 5.1.0 からの frame の口（`GET /api/frames/usage`。表は `usage`・`events`・`work`）を、ほかと同じデータソースとして設定に書く。**設定を替えないと起きない**（`HEXASCOPE_SOURCES` が要る。下の「動かし方」）。**castlist をデータソースにするなら、castlist は 5.1.0 から**要る。口（8080）・受け渡しの形（`hexascope/1`）は 0.31.0 と同じ。

- **データソースだけを読む**: server は、設定 `HEXASCOPE_SOURCES` に書いたデータソースの frame を中継するだけになった（castlist の API を自分で呼んで frame に直す翻訳は無い）。用語の項・値からの link・解説の結びは、データソースが frame に書く（列の `term`・`links`、手がかり `hints.explain`）。castlist では、castlist の設定 `CASTLIST_FRAME_GLOSSARY_URL`・`CASTLIST_FRAME_LINKS`・`CASTLIST_FRAME_AGENT_DOCS_URL`。
- **消えた設定**: `HEXASCOPE_CASTLIST_URL`・`HEXASCOPE_CASTLIST_GLOSSARY_URL`・`HEXASCOPE_CASTLIST_LINKS` は読まない。環境に残っていても起きるが、起きる時に `<名> は読まない（0.32.0 から。データソースは HEXASCOPE_SOURCES に書く）` と 1 行ずつ出す。移り方: `HEXASCOPE_CASTLIST_URL=<castlist>` は `HEXASCOPE_SOURCES` の `castlist=<castlist>/api/frames/usage` と `HEXASCOPE_SOURCE_HOSTS` の `castlist=127.0.0.1` に（castlist の frame の口は、`Host` が `127.0.0.1`・`localhost` でない問いを断る）。`HEXASCOPE_CASTLIST_GLOSSARY_URL` は castlist の `CASTLIST_FRAME_GLOSSARY_URL` に、`HEXASCOPE_CASTLIST_LINKS` は castlist の `CASTLIST_FRAME_LINKS` に。agent type の解説の結びは、castlist の `CASTLIST_FRAME_AGENT_DOCS_URL` に `HEXASCOPE_AGENT_DOCS_URL` と同じ字を書く。
- **`HEXASCOPE_SOURCES` が要る**: データソースを 1 つも書かなければ、訳を出して起きない（今までは、書かなければ組み込みの castlist だけを読んだ）。
- **新しい設定 `HEXASCOPE_DEFAULT_SOURCE`**: 既定のデータソース（`source` の無い問いを回す先。画面が初めに開く物）の名。書かなければ、`HEXASCOPE_SOURCES` に初めに書いた名。`HEXASCOPE_SOURCES` に無い名を書くと、訳を出して起きない（`HEXASCOPE_SOURCE_ALIASES` の前の名は書けない）。`HEXASCOPE_SOURCE_HOSTS`・`HEXASCOPE_SOURCE_ALIASES`・`HEXASCOPE_AGENT_DOCS_URL`・`HEXASCOPE_LISTEN` は今までどおり。
- **`/api/sources` の形**: 項は設定に書いた順に並び（今までは castlist が先）、`kind` は `external` だけ（`builtin` は無い）。既定のデータソースの名を、新しい欄 `default` に書く。`aliases` は今までどおり。
- **`/api/frame` は、`source` が無ければ既定のデータソースへ中継する**（今までは組み込みの翻訳が答えた）。上限（行・頁・継いだ大きさ・時間）と頁の辿り方は、どのデータソースも同じ。
- **消えた誤りの code**: `errors.rows.busy`・`errors.rows.waited`・`errors.upstream`・`errors.table.unknown` は返さない。並びが一杯・順待ちで期限・聞けない時は、どのデータソースでも `errors.source.busy`・`errors.source.waited`・`errors.source.upstream` で返る。知らない表は、データソースが断り、`errors.source.refused` で返る（`table` の名の形が悪い時の 400 `errors.source.table` は今までどおり）。
- **起動の行**: `castlist=`・用語集・link の欄が無くなり、`sources=` の後ろに `default=<既定のデータソースの名>` が付いた。「castlist を読んだ」の記録の行も無い（データソースの記録の行は今までどおり）。
- **振る舞いの変わり**: 組み込みの翻訳だけがしていた事は無くなり、データソースの決まりになる。長い期間を 31 日の窓に分けて読むことはしない（期間はそのままデータソースに渡す。366 日まで）。`from` が `to` より前でない問いに、空の frame を返す特別な扱いは無い（データソースに渡す）。知らない `table` を server が自分で 404（`errors.table.unknown`）にすることは無い（データソースが断る）。
- **継いだ本文の上限を 48 MiB に上げた**（今までは 24 MiB）: 列の多い行（22 列・1 行 266 byte ほど）は、今までは 8 万 2 千行ほどで `size` で切れた。この版からは、行の上限（10 万行）に先に届く（8 頁・109,600 行・27.9 MiB を読み、`pages` で切れる）。1 行がもっと長いデータソースは、今までどおり `size` で切れる（48 MiB まで）。上限いっぱいまで継いだ時の server の memory の山は 64 MiB ほど（2026-12-12 に測った。試験 `rows_memory` の線は 150 MiB）で、container の memory（200 MiB）は替えなくてよい。
- **結ぶ見え方の後ろの表**: 結ぶ見え方の後ろの表が、順を待って期限が来た時に、502 でなく 503（`errors.source.waited`）を返す。
- **画面: 既定のデータソース**: 「castlist（組み込み）」の扱いは、既定のデータソース（`/api/sources` の `default`）の扱いになった。`#source` の無い URL は既定のデータソースを開き、URL の `source=` は既定のデータソースなら書かない。一覧に無い `#source` の名と、一覧が読めない時は、既定のデータソースを出して帯で知らせる（「…既定のデータソース（名）を出しています。」）。切り替えの並びは設定に書いた順。行が無い時の字は「この期間に、行は有りません。」。届かない時の題は、どのデータソースでも「（データソースの名）に届きません」。
- **開発**: 生成した castlist の client（`crates/castlist-client/`）・定義の写し（`model/`）・`ci/gen.sh`・`ci/upstream.env`・`ci/castlist-binary.sh`・並べ比べ（`ci/compare-frames.sh`）と、CI の job `model` は無い。ブラウザの試験と image の試しは、castlist でなく、見本の frame を返す `e2e/frame-stub.mjs` を相手にする。main の必須の check は `test`・`web`・`e2e`・`image`・`advisories`・`docs` の 6 つ。castlist の版を上げる手順は無い。server の依存から、生成した client と Smithy の runtime（`aws-smithy-*`）が外れた（`Cargo.lock` の package は 451 から 366）。image に入る `hexascope-server.third-party.txt` も、その分短い。
- **動かし方**: image の版を替え（`ghcr.io/uraitakahito/hexascope:v0.32.0`）、**設定を替えて**起こし直す。castlist を読んでいたなら、先に castlist を 5.1.0 以上に上げ、`HEXASCOPE_CASTLIST_*` を上の「消えた設定」のとおり `HEXASCOPE_SOURCES`・`HEXASCOPE_SOURCE_HOSTS` と castlist の設定に移す（本の「動かす」の「0.31.x から上げる」）。`HEXASCOPE_SOURCES` の初めに castlist を書けば、前の URL（`#source` の無い物・`#source=castlist`）はそのまま開ける。data が無いので、写しも移行も要らない。

## 0.31.0

外のデータソースの頁（`next`）を server が辿り、表の一覧をデータソースの frame から読み、castlist を外のデータソースとして読めるようにした版。castlist 5.1.0 が、自分で受け渡しの frame を返すようになった（`GET /api/frames/usage`）のに合わせるため。設定を替えなければ、今までどおり組み込みの castlist の翻訳が読み、**呼ぶ先の castlist の要る版は 4.1.0 からのまま**（呼ぶ操作と読む欄を替えていないため。この版から、試験の相手は castlist 5.1.0 で、4.1.0 を相手にした試験は流していない。castlist を外のデータソースとして読む時だけ、5.1.0 から）。口（8080）は 0.30.0 と同じ。受け渡しの形（`hexascope/1`）には、任意の手がかり `tables` と、途中までの訳 `size`・`pages`・`time` を足した（古い hexascope は捨てて読む）。

- **外のデータソースの頁を辿る**: 外のデータソースの答えに `next`（頁の印）があれば、server が同じ問い（`from`・`to`・`table`）に `next` を付けて続きを聞き、`next` の無い頁まで辿って、列ごとに継いだ 1 つの frame を返す（今までは辿らず、1 頁目だけを返した。画面は頁を知らない。辿るかどうかの設定は無い）。2 頁目からは、列の記述と表の名が 1 頁目と同じかも見る。続きの頁が読めない・合わない・聞けない時は、1 頁目と同じ 502（読めた頁の行も返さない）。データソースが自分で切った頁（`truncated: true`）に当たれば、そこで止め、その印と訳と `next` をそのまま返す。
- **辿る上限と「途中まで」**: 行 10 万・頁 64・継いだ本文 24 MiB・読む全体 15 秒のどれかに届けば、頁の境で止め、そこまでの行を 200 で返す（`truncated: true`、訳 `truncatedBy` は `pages`・`size`・`time`、止めた所の `next`）。頁 1 つは今までどおり 4 MiB まで（越えれば 502）。**列の多い行は、行の上限より先に継いだ大きさの上限に届く**（castlist の使用量と同じ 22 列・1 行 266 byte ほどなら、8 万 2 千行ほどで `size` で切れる。期間を短くすれば全部を読める）。container の memory（200 MiB）は替えなくてよい。
- **並んで待つ問いは 8 つまで**（今までは 4 つ。頁を辿る問いが順を長く握るため。9 つ目は待たせずに 503）。
- **順を待って期限が来た時は 503**: 1 頁目を読む内に期限（15 秒）が来ても、並んで待った長さが読んだ長さより長ければ、502 `BadGateway` でなく 503 `Unavailable` を返す（期限を使ったのは並びなので。今までは、後ろに並んだ表が 502 になり、画面が「届きません」と出した）。
- **画面: 大きさで切れた時の字**: 答えが途中までで訳が `size` なら、「途中まで: 読む大きさの上限で止めました。期間を短くすると、全部を読めます。」と出す（`data-truncated` の値にも `size`）。
- **表の一覧はデータソースが述べる（手がかり `tables`）**: データソースは、どの表の frame にも、手がかりの任意の欄 `tables`（`name` と任意の `label`。並びの初めが既定の表）に自分の表を並べられる。画面は、それで結びの表を照らす。`/api/sources` の外のデータソースの項にも、server が最後に読めた frame の `tables` を書く（まだ読めていなければ書かない。memory に持つだけで、起こし直すと消える）。組み込みの castlist の翻訳は、frame には書かない（3 つの表の一覧は、今までどおり `/api/sources` の castlist の項で渡す）。Schema（`hexascope-1.schema.json`）にも足した。
- **castlist を外のデータソースとして読める**: 設定 `HEXASCOPE_SOURCES` に名 `castlist` を書くと（例 `castlist=http://castlist.box:8080/api/frames/usage`。今までは使えない名だった）、`source` の無い問いと `source=castlist` の問いを、組み込みの翻訳でなく、書いた先に中継する。castlist は `Host` で名を確かめるので、`HEXASCOPE_SOURCE_HOSTS` に `castlist=127.0.0.1` も書く。その時、`HEXASCOPE_CASTLIST_URL` は書かなくてよく、`HEXASCOPE_CASTLIST_GLOSSARY_URL`・`HEXASCOPE_CASTLIST_LINKS` は効かない（用語集と link は、castlist の側の設定で castlist が frame に書く。agent type の解説の結びも同じで、castlist の `CASTLIST_FRAME_AGENT_DOCS_URL` を `HEXASCOPE_AGENT_DOCS_URL` と同じ字にする）。`/api/sources` の castlist の項の `kind` は `external` になる。名を書かなければ、今までどおり（戻す時は、名 `castlist` の項を消して起こし直す）。
- **castlist の定義を 5.1.0 に**: castlist の client を castlist 5.1.0 の定義（`ci/gen.sh`・`ci/upstream.env`）で作り直した。組み込みの翻訳が呼ぶ操作（`ListUsage`・`ListEvents`・`ListWork`）と読む欄は替わらない。e2e と image の試験の相手は castlist 5.1.0。
- **開発: 並べ比べ**: 2 つの hexascope（組み込みの翻訳と、castlist を外のデータソースとして読む物）の frame を、3 つの表 × 3 つの期間 × `source` の有無で比べる道具 `ci/compare-frames.sh` を足し、e2e で流す（本の「開発」の「並べ比べ」）。
- **文書**: 頭の説明を、多次元のデータを見る画面としての言い方に替え、概要と「動かす」から、特定の使い方だけの話を外した。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.31.0`）。設定は 0.30.0 と同じで動く（castlist は 4.1.0 からのまま。試験の相手は 5.1.0）。castlist を外のデータソースとして読むなら、**先に castlist を 5.1.0 に上げ**、`HEXASCOPE_SOURCES` と `HEXASCOPE_SOURCE_HOSTS` に上の字を足して起こし直す。data が無いので、写しも移行も要らない。

## 0.30.0

castlist の呼び名「アクター」を「セッション」に替えた版（t-2gjz）。castlist 4.1.0 が、答えのセッションを新しい名の欄で返し、前の名（`actor`）の操作と欄を `@deprecated` にしたのに合わせるため。**呼ぶ先の castlist は 4.1.0 から**要る（0.29.x までは 2.5.0 から）。口（8080）・受け渡しの形（`hexascope/1`）は 0.29.1 と同じ。

- **列 `actor` を `session` に**: castlist の翻訳の表（使用量・出来事・仕事）の列 `actor` を `session`、隠した鍵の列 `actorId` を `sessionId`（`entity: "session"`）にし、結び（使用量と出来事・使用量と仕事）の `on` も `session` にした。見せる名は「セッション」（英語 “Session”）、点の種類の名は「セッションごとの使用量と出来事の数」・「セッションごとの使用量と仕事」。本と画面の字の「アクター」も「セッション」に替えた（`ci/check-wording.sh` が鉤括弧の外の「アクター」を止める）。
- **画面: 前の名の URL**: URL の欄（頭の付いた欄も）と表の並べ（`sort=`）の `actor`・`actorId` を `session`・`sessionId` で読み、前の名を書いた URL で開いたら、開いてすぐ今の名に書き替える。絞りと選んだ点の字は替えない。
- **用語集の項 `castlist.session`**: `HEXASCOPE_CASTLIST_GLOSSARY_URL` を書いた時、列 `session` の `term` を項 `castlist.session` に結ぶ（今までは列 `actor` → `castlist.actor`）。
- **castlist の呼び**: castlist の client を castlist 4.1.0 の定義（`ci/gen.sh`・`ci/upstream.env`）で作り直し、答えのセッションを新しい名の欄（`ListUsage`・`ListWork` の行の `sessionId` と頁の `sessions`、`ListEvents` の行の `sessionId`・`sessionName`）で読むようにした。呼ぶ操作（`ListUsage`・`ListEvents`・`ListWork`）は替わらない。前の名（`actorId`・`actorName`・`actors`）は読まず、server の crate の lint `deprecated = "deny"` で読み残しを止める。
- **新しい名の欄が無い・空の答えは誤り**: 行の `sessionId`、行が在る頁の `sessions`（出来事の表は行の `sessionId`・`sessionName` も）が無い・空の答えは、読めない答え（502 `BadGateway`）とする。4.1.0 より前の castlist はこれらの欄を返さないので、castlist の表はどれも 502 になり、画面は「castlist に届きません」と出す。e2e と image の試験の相手も castlist 4.1.0。
- **設定 `HEXASCOPE_CASTLIST_LINKS` の鍵**: 列の id の鍵 `actor`・`actorId` は `session`・`sessionId` に替わった（型の置き字も `{session}`・`{sessionId}`）。前の鍵は読まない（castlist の表に無い列として、訳を出して起きない）。
- **動かし方**: **先に castlist を 4.1.0 に上げ**、image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.30.0`。本の「動かす」の「版を上げる」）。`HEXASCOPE_CASTLIST_LINKS` に `actor`・`actorId` の鍵（置き字 `{actor}`・`{actorId}`）を書いていれば、`session`・`sessionId` に替える。ほかの設定は 0.29.1 と同じ。data が無いので、写しも移行も要らない。

## 0.29.1

切り替えの button の字の直し（t-wbzy。0.29.0 のレビューの提案）。呼ぶ先の castlist の要る版・設定・口（8080）・URL・受け渡しの形は 0.29.0 と同じ。

- **castlist の題を「AI の記録」に**（英語 “AI records”。今までは「AI の使用量」・“AI usage”）: castlist の frame の `source.title` は、使用量・出来事・仕事のどの表でも同じ字なので、表でなくデータソースの全体を指す字にした（出来事や仕事の表を読んでいる時に、button の字と中身がずれないため）。
- **画面: 題が重なれば名を添える**: 切り替えの button の題が、ほかのデータソースの題と同じなら、「題（名）」（英語は「Title (name)」）と出す（吹き出しを見るまで見分けられなかった）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.29.1`）。設定は 0.29.0 と同じ。

## 0.29.0

データソースの切り替えに frame の題を出し、前の名で開いた URL を今の名で読む版と、1 点が何を束ねた物かと、データソースが長い期間を断った訳を画面に出す版（t-wbzy）。castlist 4.0.0 が取り置きの間の frame の名を `castlist-cache` から `request-intervals` に替えたのに合わせるため。呼ぶ先の castlist の要る版（2.5.0 から。仕事の表は 3.1.0 から）・口（8080）・受け渡しの形（`hexascope/1`）は 0.28.0 と同じ。

- **設定 `HEXASCOPE_SOURCE_ALIASES` を足した**（任意）: 外のデータソースの前の名。`前の名=今の名` を `,` で並べた字（例 `castlist-cache=request-intervals`）。今の名は `HEXASCOPE_SOURCES` に在る名だけ。前の名は、今あるデータソースの名と `castlist` に重ねられず、2 度書けない。形が違えば、訳を出して起きない。server は前の名を読み替えない（`/api/frame?source=<前の名>` は今までどおり 404 の `errors.source.unknown`）。
- **`/api/sources` に `title` と `aliases` を足した**（どちらも任意）: 外のデータソースの項に、server が最後に読めた、題の在る frame の題 `title`（`{"ja": …, "en": …}`。在る言語だけ。起こし直すと、また読めるまで無い）。答えの頭に、前の名から今の名への `aliases`（設定が無ければ書かない）。
- **画面: 切り替えの button に題**: データソースの題を知れば（一覧の `title` か、読めた frame の `source.title`）、名でなく題を出し、名は指を乗せた時の吹き出しに出す。castlist は、読めた後は「AI の使用量」。`data-sources` の欄は今までどおり名。
- **画面: 前の名の URL**: `#source=` が `aliases` の前の名なら、今の名のデータソースで開き、URL の `#source=` も今の名に書き替える（帯は出さない）。一覧にも `aliases` にも無い名は、今までどおり castlist で開き、帯に出す。
- **画面: 1 点の単位**: 左の盤の点の種類の段の下に、1 点が何を束ねた物かを 1 行で出す。frame の時刻の列の幅（`bucketMs`）と鍵の列（`key`）だけから作る（例「1 点 = モデル・アクター・agent type ごとの 10 分（UTC）」。鍵が無ければ「1 点 = 10 分（UTC）」、どちらも無ければ「1 点 = 1 行」）。鍵の名は `・`（英語は `, `）でつなぐ。隠した鍵の列は、`entity` と同じ名の見せる列の名で出し（`actorId` → アクター）、その列が無ければ隠した列の `label` か「隠した鍵」で出す（鍵が在ることは落とさない）。
- **データソースが問いを断った時の訳**: 外のデータソースが問いの中身を断る番号（400・413・414・422）を返したら、server は 502 の `errors.source.refused`（`values.n` に番号）を返す（今までは「届かない」と同じ扱い）。404・410・401・403・429 などのほかの 4xx は、短い期間では直らないので、今までどおり `errors.source.upstream`（「届きません」。設定の URL や守りを疑う）。画面は「<名> が、この問いを断りました（<番号>）」と「長い期間を断るデータソースがあります。短い期間で読み直してください」を出す（castlist 4.0.0 の `request-intervals` などは、長い期間を 400 で断る）。
- **時の帯の棒の幅と 1 点の幅の字**: 分に割り切れない幅は秒（「30 秒」）、秒にも割り切れなければミリ秒で出す（今までは分に切り捨て、30 秒の枠が「0 分」と出た）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.29.0`。本の「動かす」の「版を上げる」）。castlist を 4.0.0 にしたなら、`HEXASCOPE_SOURCES` の `castlist-cache=http://castlist.box:8080/api/frames/cache-gaps` を `request-intervals=http://castlist.box:8080/api/frames/request-intervals` に、`HEXASCOPE_SOURCE_HOSTS` の `castlist-cache=127.0.0.1` を `request-intervals=127.0.0.1` に替え、`-e HEXASCOPE_SOURCE_ALIASES=castlist-cache=request-intervals` を足す（前の URL で開いた画面が今の名で読む）。data が無いので、写しも移行も要らない。

## 0.28.0

見る人が軸・色・大きさに選ぶデータの項目の呼び名「欄」を「項目」に替えた版（t-zpjz）。見せる字だけを替え、呼ぶ先の castlist の要る版・設定・口（8080）・URL・受け渡しの形は 0.27.0 と同じ。

- **呼び名「欄」を「項目」に替えた**（t-zpjz）: 画面の字（左の盤の見出し「項目の割り当て」とその注・図の無い時の注・同じ尺度にそろえられない訳「数の項目でない」「単位の無い項目」・値段の注）・本と README（見出し「項目」「凡例の注と項目の説明」など。頭の「見る人が選んだ欄（次元）で」は「見る人が選んだ項目で」にし、量も選べるので「次元」を消した）・誤りの文（`名の項目でない列…`・`…名の項目の字か整数の列でない`）。英語の画面は替えない。JSON の鍵・`data-` の欄・`/healthz` の欄・castlist の API の欄の名（`apiRequestCount` など）・絞りの入力の欄は「欄」のまま。字の見張りは足さない（「欄」は上の意味で残る）。
- **本の「動かす」**: 設定の `,` で区切った 1 つを指す「項目」を「項」にした（「項目」を 1 つの意味にするため）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.28.0`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。

## 0.27.0

外のデータソースに送る Host を、データソースごとに書けるようにした版（AI-75）。入口の守りが Host を `127.0.0.1`・`localhost` に限るデータソース（castlist 3.2.0 の取り置きの間の frame `castlist-cache` など）を、container の名（`castlist.box`）で聞けるようにするため。呼ぶ先の castlist の要る版・口（8080）・URL・受け渡しの形（`hexascope/1`）は 0.26.0 と同じ。

- **設定 `HEXASCOPE_SOURCE_HOSTS` を足した**（任意）: `名=<host>[:<port>]` を `,` で並べた字（例 `castlist-cache=127.0.0.1`）。名は `HEXASCOPE_SOURCES` に書いたデータソースの名で、そのデータソースに送る `Host` だけを替える（つなぐ先は `HEXASCOPE_SOURCES` の URL のまま）。書かなければ、今までどおり聞く先の `<host>:<port>` を送る。形の違う項・名の字の誤り・同じ名の 2 度書き・`HEXASCOPE_SOURCES` に無い名・形の違う host は、訳を出して起きない。
- **起きた時の行**: `sources=` に、送る Host を替えたデータソースだけ `名(host=<字>)` と添える（聞く先は今までどおり出さない）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.27.0`。本の「動かす」の「版を上げる」）。`HEXASCOPE_SOURCES` に `castlist-cache=http://castlist.box:8080/api/frames/cache-gaps` を足すなら、`-e HEXASCOPE_SOURCE_HOSTS=castlist-cache=127.0.0.1` も足す。data が無いので、写しも移行も要らない。

## 0.26.0

選んだ点の値から、その値の記録の画面へ結ぶ link を足した版（t-qppj）。hexascope は行き先を知らない: link の型はデータソースが受け渡しの列に書き、castlist の分は起こす行の設定から翻訳が書く。呼ぶ先の castlist の要る版・口（8080）・URL・受け渡しの版（`hexascope/1`）は 0.25.0 と同じ（受け渡しに任意の欄を 1 つ足しただけで、今のデータソースは変えなくてよい）。

- **受け渡しの列に `links` を足した**: 値を埋める URL の型（`url`。`{列の名}` が置き字）・link の名（`label`）・出さない値（`except`）の配列（列に 4 つまで）。置き字は path・query・fragment にだけ置け、同じ frame の名の欄（`dimension`）の字か整数の列だけを受ける（隠した列も）。芯は、置き字を除かずに素の型へ `term` と同じ確かめを掛け、埋めた URL にも掛けて host が型の host と同じ時だけ出す（値に依らず、開く host は型の host のまま）。値は URL の 1 段として逃がし、無い値・空・`.`・`..`・`except` の値・名の無い印「（無し）」には出さない。形の悪い項は、その項だけを捨てる。名を付けた結び（`joined`）の結んだ表の列は `links` を持たない。JSON Schema は型の字の決まり（host と置き字の形・4 つ・`except` の 16）を持つ（置き字の列が在るかと役は、Schema では見られず芯だけが見る。本の「受け渡し」の「列」・「データソースを作る」の「値から記録へ結ぶ」）。
- **設定 `HEXASCOPE_CASTLIST_LINKS` を足した**（任意）: castlist の列の id → `links` の項の配列、の JSON の object（例 `{"key":[{"url":"https://tracker.example/tasks/{key}","label":{"ja":"課題の記録"}}]}`）。castlist の翻訳が、その列を持つ表（使用量・出来事・仕事）の frame の列に `links` を書き、`except` に「（無し）」を足す。設定は狭く読み、形の悪い項・知らない鍵・同じ列の 2 度書き・空の並び・castlist の表に無い列は、訳を出して起きない。起きた時の行に `castlist_links=<書いた列の id>`（`castlist_glossary=` の後・`sources=` の前。型の URL は出さない。書かなければ `castlist_links=-`）。
- **画面**: 右の盤（選んだ点）の、`links` の在る欄の値の下に、項ごとに「<名> ↗」（名が無ければ「開く ↗」）と開く先の host。押すと、用語集の link と同じく新しい tab で開く（opener と referrer を渡さない。画面は先を読まない。CSP は変わらない）。指を乗せた時の枠・表・結んだ点には出さない。`data-` の欄に `data-links`（選んだ点の link を `<列の id>=<URL>` で並べた物）。
- **字の見張り**: `ci/check-wording.sh` が、値からの link の行き先の path と名を、公開する字と code に書いていないかを見る（CHANGELOG.md のほか）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.26.0`。本の「動かす」の「版を上げる」）。link を出すなら、起こす行に `-e 'HEXASCOPE_CASTLIST_LINKS=…'` を足す（JSON なので `'…'` で囲む。書かなければ link は出ず、ほかは 0.25.0 と同じ）。data が無いので、写しも移行も要らない。

## 0.25.0

castlist の仕事の表（`?table=work`）と、使用量の表と仕事の表をアクターで結ぶ点の種類「アクターごとの使用量と仕事」を足し、欄「圧縮の窓」を足した版（t-ytmq）と、時の帯の棒の境を UTC の区切りに揃えた版（t-3fn5）。呼ぶ先の castlist の要る版は今までどおり 2.5.0 から（**仕事の表だけは castlist 3.1.0 から**）。設定・口（8080）・URL・受け渡しの形（`hexascope/1`）は 0.24.0 と同じ。

- **仕事の表を足した**（t-ytmq）: `GET /api/frame?table=work` が、castlist の `ListWork`（castlist 3.1.0 で足した、アクターの仕事の出来事。レビュー・終えた・merge・台帳の件）を、起きた時刻（`occurredAt`）の窓 `[from, to)` で読み（31 日までの窓に分け、頁の印を辿る）、仕事の frame（表 `work`）にして返す。列は `time`・`actor`・`actorId`（鍵・隠す・`entity: "actor"`）・`compactWindow`・`key`（課題）・`kind`（種類。鍵）・`verdict`（レビューの答え）・`targetKind`（先の種類）と、足す数 `work`（どの行も 1。主の量）・`reviews`・`rejects`・`concerns`・`dones`・`merges`・`incidents`（当たる行は 1）・`rounds`（レビューの回）と、比 `rejectRate`（差し戻し ÷ レビュー）・`roundsPerReview`（回 ÷ レビュー）。数は castlist の行の種類と答えを 1 と 0 に書き換えただけで、hexascope は値を持たない。上限（1 頁 1,000 行・20 頁・2 万行・5 秒）と読む順は出来事の表と同じ（本の「概要」の「仕事の表」）。3.0.x までの castlist では、仕事の表だけが 502 になる（使用量と出来事の表は今までどおり）。
- **点の種類「アクターごとの使用量と仕事」**（`usage-work`）: 使用量の表と仕事の表の frame の手がかりに、2 つの表をアクターの id で結び使用量のアクターをみな残す結びを書いた。castlist だけでも、点の種類の段に 3 つ目の button が出る（段は 2 行になる）。選ぶと `?table=usage` と `?table=work` を読んで結び、結んだ点では、横に使用量の列（例 金額 `0.cost`）、縦に仕事の比（例 差し戻しの率 `1.rejectRate`）を置ける。仕事の無いアクターの比は無い（下の端に置き「—」）。
- **欄「圧縮の窓」を足した**（`compactWindow`）: アクターのラベル `tpm.compact-window` の字（読み解かない）。ラベルの無いアクターは「（無し）」（役割・課題と同じ）。使用量の表では課題の次の欄（選び・表の欄が 21 に）、仕事の表にも同じ列。字の絞りにも効く。吹き出しには出さず、右の盤では終わりの欄。
- **`/api/sources` の castlist の表の一覧に `work` が増えた**（`{"name": "work", "label": {"ja": "仕事", "en": "Work"}}`。3 つ目）。記録の行 `castlist を読んだ` の `table=` に `work` が増えた。
- **呼ぶ先の castlist**: castlist 3.1.0 の定義（`ci/gen.sh`・`ci/upstream.env`）で client を作り直した（`PutWork`・`ListWork` が増えた。使うのは `ListWork` だけ）。e2e と image の試験の相手も castlist 3.1.0。
- **時の帯の棒の境を、棒の幅の UTC の区切りに揃えた**（t-3fn5。hexascope#113）: 棒の初めを期間の始まりでなく、それを含む棒の幅の UTC の区切りに下げる（10 分の棒は :00・:10・…、1 時間の棒は毎時 0 分、1 日の棒は UTC の 0 時。時刻の軸の目盛りと同じ所）。両端の棒は期間の中の部分だけを細く描き、高さは期間の中の点だけの和（期間の外の点は今までどおり数えない）。そのため棒の数は、区切りに乗らない期間で 1 つ多い（1 時間 → 7 本・1 日 → 145 本・7 日 → 169 本）。棒の幅の選び（400 本まで）は、区切りに下げた初めから数えるが、今の期間では選ぶ幅は替わらない。server は変えていない。

## 0.24.0

画面で替えた条件を URL の `#` に書き替え、読み込み直すと同じ表示で開くようにし（HEXASCOPE-8）、期間の選びに「1 時間」「1 日」を足した（t-6mnf）版。呼ぶ先の castlist の要る版（2.5.0 から）・設定・口（8080）・受け渡しの形は 0.23.0 と同じ。

- **条件を替えると URL を書き替える**（HEXASCOPE-8 の段 1）: 期間（`days=` か `hours=1`）・図・欄の割り当て・刻み方・そろえ・データソース・点の種類・時の窓・絞り・言語を、落ち着いてから（0.3 秒。引いている間と再生中は待つ）`#` に書く。`history.replaceState` で替えるので、履歴は増えない（戻るは今どおり前のページへ）。開いただけでは書かない。欄は、開いた URL に在った物と、見る人が選んだ物だけを書く。開いていない方の図の欄は `space.` / `scatter.` を頭に付ける（例 `#space.x=model`。読む側も足した）。`lang=` は、開いた URL に在ったか、言語を替えた時だけ書く。
- **表・並べ・選んだ点・空間の目も書く**（段 2）: 新しい引数 `sheet=open`（表を出している）・`sort=[-]<列の id>`（表の並べ。`-` で大きい順）・`pick=<時の枠>/<値>/…`（選んだ点の鍵）・`eye=<横>,<縦>,<遠さ>`（空間の目。小数 2 桁）。初めの並べ・初めの目と同じなら書かない。開いて初めの答えで 1 度だけ当て、列や点が無ければ当てない。
- **`pick=` には点の鍵の値がそのまま載る**: アクター・モデルなどで選んだ点なら、そのアクターの id などが URL に出る。URL を人に渡す時は気を付ける。
- **受け入れた違い**: 読み込み直した後は、見る人が選んで URL に書かれた欄が「開いた URL の欄」になるので、データソースを替えても残る（読み込み直さなければ今どおり初めの欄から）。
- **期間に「1 時間」「1 日」を足した**（t-6mnf）: 上の帯の期間の選びが 1 時間・1 日・7 日・31 日・90 日・1 年になった。URL は 1 時間が `#hours=1`、1 日が `#days=1`（`hours` と `days` は同じ置き場で、後に書いた読める物）。時の帯の棒の幅に 10 分を足し（1 時間 → 10 分 6 本・1 日 → 10 分 144 本）、再生の初めの窓の幅は「期間の 6 分の 1 を越えない、10 分・1 時間・1 日のいちばん広い物」にした（7 日から上は今と同じ 1 日）。時刻の軸の目盛りに、3 時間までは 1 時間ごと・1 時間より狭い幅は 10 分ごとの段を足した。上の帯の部品が増えた分、狭い窓の詰め方に入る幅が 70 ほど上がった（日本語で 610 ほど）。server は変えていない。

## 0.23.0

欄「アクター」の ℹ を、castlist の用語集の項 アクター（`castlist.actor`）に結んだ版（t-a2h6）。呼ぶ先の castlist の要る版（2.5.0 から）・設定・口（8080）・URL・受け渡しの形は 0.22.0 と同じ。

- **欄「アクター」を用語集の項に結んだ**（t-a2h6）: 設定 `HEXASCOPE_CASTLIST_GLOSSARY_URL` が在る時、castlist の翻訳の表 `CASTLIST_TERMS` の列 `actor` に、項 `castlist.actor` の URL を `term` として書く。左の盤の欄の名の ℹ（と右の盤）に「用語集で読む ↗」が出る（前は「用語なし」）。出来事の表（`?table=events`）の frame にも同じ表を当てるようにしたので、出来事の表の欄「アクター」も同じ項に結ぶ（出来事の表のほかの列は表に無いので書かない）。

## 0.22.0

呼ぶ先の castlist の client を 3.0.0 の定義で作り直し（t-m4kv の段 5）、呼び名「席」を「アクター」に替えた（t-65wy）版。**呼ぶ先の castlist は 2.5.0 から要る**（0.21.0 は 2.3.0 から）。欄の id・設定・口（8080）・URL・受け渡しの形は 0.21.0 と同じ。

- **呼び名「席」を「アクター」に替えた**（t-65wy）: castlist（アクターの台帳）と callboard の呼び名にそろえた。画面の字は、欄の名「アクター」（英語の画面は `Actor`）・表の絞り込みの注・点の種類の名「アクターごとの使用量と出来事の数」（英語の画面は `Usage and event count by actor`。量と出来事を並べていたので、出来事の「数」と言う。名が入る知らせの字も同じ）。本・受け渡しの例・コードの注釈と試験の「席」も替えた。欄の id（`actor`・`actorId`）・結びの id（`usage-events`）・URL の `#points=usage-events` は替えない。字の見張り（`ci/check-wording.sh`）が、前の呼び方「席」を止める（CHANGELOG.md は見ない）。
- **呼ぶ先の castlist**: castlist 3.0.0 の定義（`ci/gen.sh`・`ci/upstream.env`）で client を作り直した。答えの前の名（`turns`・`maxContext`）を読む道を外し、新しい名（`apiRequestCount`・`peakTotalInputTokens`）だけを読む。**castlist 2.5.0 から要る**（2.4.0 までの castlist の答えには新しい名が無く、この版は 0 で読む）。

## 0.21.0

呼び名「データ源」「源」を「データソース」に替えた版（t-tbj5）。見せる字だけを替え、呼ぶ先の castlist の要る版（2.3.0 から）・設定・口（8080）・URL・受け渡しの形は 0.20.0 と同じ。

- **呼び名「データ源」「源」を「データソース」に替えた**（t-tbj5）: 画面の字（左の盤の見出し「データソース」・点の種類「データソースのまま」・知らせの帯）・本（題「データソースを作る」・「外のデータソース」など）・誤りと記録の行の字（`データソースに聞けない` など）。英語の画面の見出しは `Data source`・`Data source rows`。設定の名（`HEXASCOPE_SOURCES`）・口（`/api/sources`・`?source=`）・URL の `#source=`・受け渡しの欄（`source`）・`data-source` の欄・誤りの印（`errors.source.*`）は替えない。字の見張り（`ci/check-wording.sh`）が、前の呼び方「源」を止める（CHANGELOG.md は見ない。出した版の記録に前の呼び方が残るため）。

## 0.20.0


castlist の使用量の欄の名替え（t-m4kv。castlist 2.5.0 で足した新しい名）に合わせ、欄の id を替え、用語集の link を欄「agent type」にも出し（t-4c67）、画面の右下の licenses の link を時の帯の棒に重ならない所へ移した（t-xkc3）版。呼ぶ先の castlist の要る版（2.3.0 から）・設定・口（8080）は 0.19.0 と同じ。

- **欄の id**: `turns` → `apiRequestCount`（リクエスト数）、`maxContext` → `peakTotalInputTokens`（最大の total input tokens）。画面の字（「リクエスト数」「最大の total input tokens」）は替えない。`/api/frame` の frame の列の名・`data-` の欄の値・訳の鍵（`dim-api-request-count`・`dim-peak-total-input-tokens`）も新しい id。単位は `{request}`。
- **前の URL**: `#x=turns`・`#z=maxContext` など、前の id を書いた URL は、今の id で読む（ずっと残す）。
- **呼ぶ先の castlist**: castlist 2.5.0 の定義で client を作り直した。答えの新しい名（`apiRequestCount`・`peakTotalInputTokens`）を読み、無い答え（2.5.0 より前の castlist）は前の名で読む（前の名を読む道は、castlist 3.0.0 で前の名を外す時に外す）。要る版は今までどおり 2.3.0 から。
- **用語集の link が手伝いの種類の欄にも出る**（t-4c67）: `HEXASCOPE_CASTLIST_GLOSSARY_URL` を書いた時、castlist の翻訳が欄「agent type」（列 `agent`）にも用語集の項（`castlist.agent-type`）の `term` を書く。左の盤の ℹ と右の盤に「用語集で読む ↗」が出る（設定は替わらない）。
- **画面: licenses の link を canvas の下の行に移した**（t-xkc3）: 右下の許しの文への link（`licenses`）は、canvas の右下の隅に重ねていたので、時の帯の棒（散布図）や右の盤（空間）に重なっていた（0.17.0 から）。canvas の下に細い行（高さ 18）を設け、その右の端に置く。canvas（画面）はその分だけ低くなる。link の先は替わらない。

## 0.19.0

外の源を足せるようにし（server の側。t-uh32 の段 2-1）、画面で源を選べるようにし（t-uh32 の段 2-2）、源が名を付けた結びを画面で結び、castlist の出来事の表を足した（t-uh32 の段 3）版と、欄の名・凡例の注・欄を 2 つ足す直し（t-g663）・カテゴリの軸の区画（t-hht8）・用語集への link（t-4c67）・欄の名「agent type」（t-6j58）。castlist だけでも、左の盤に点の種類「席ごとの使用量と出来事」が出る。源が castlist だけなら、画面の見え方（左の盤の点の種類の段・t-g663 の欄の名と欄・t-hht8 のカテゴリの軸の区画・設定を書いた時の t-4c67 の用語集の ℹ・t-6j58 の欄の名「agent type」のほか）・呼ぶ先の castlist の要る版（2.3.0 から。足した 2 欄は 2.4.0 から）・口（8080）は 0.18.0 と同じ。

- **設定が 1 つ増えた**: `HEXASCOPE_SOURCES`（任意）。受け渡しの frame（`hexascope/1`）をそのまま返す外の源を、`名=http://<host>:<port>/<path>` の形で `,` で並べる。書かなければ、源は今までどおり castlist だけ。名の字・名の重なり（`castlist` と同じ名も）・聞く先の形が違えば、訳を出して起きない（本の「動かす」の「設定」）。
- **口が 1 つ増えた**: `GET /api/sources`。源の名と種類（`builtin`・`external`）を返す。聞く先の URL は出さない。
- **`/api/frame` に引数 `source` が増えた**: `?source=<名>` で外の源の frame を中継する（`from`・`to` と、書かれた `table`・`next` を付けて `GET` し、frame として確かめてから、字を変えずに返す。覚えない）。`source` が無いか `castlist` なら、今までと同じ castlist の翻訳。知らない源の名は 404、源に聞けない・大きすぎる・型が `application/json` でない・frame として読めない・問いと合わない（`source.name` が設定の名と違う・`from`・`to` が問いと違う時刻・問いに書いた `table` と違う）答えは 502、並びが一杯なら 503。上限は、読む全体 15 秒・答え 4 MiB（源ごと）・同時に読むのは外の源みなで 1 つ（並ぶのは 4 つまで。castlist の翻訳の並びとは別）（本の「概要」の「外の源」）。
- **起きた時の行に `sources=` が増えた**: `hexascope <版> listen=… castlist=… agent_docs=… castlist_glossary=… sources=<外の源の名を , でつないだ物>`（無ければ `sources=-`）。聞く先は出さない。
- **記録の行が増えた**: 外の源に聞けなかった時の `源に聞けない`、読めない frame の時の `源の答えを frame として読めない`、問いと合わない frame の時の `源の答えが問いと合わない`（どれも `source=` 源の名・`api=` 聞く先・`error=` 詳しい訳）。
- **画面で源を選べる**: 画面は開いた時に `/api/sources` を読み（読めなければ一覧は無いまま castlist を読み、次の読み直しの時に一覧も読み直す）、源が 2 つ以上なら、左の盤の頭（欄の割り当ての上）に「源」の切り替えを出す。押すと `/api/frame?source=<名>`（castlist は `source` を付けない）で読み直す。替えると、前の答え・選んだ点・欄の割り当て（入口の URL で決めた欄のほかは、新しい frame の手がかりで初めから）・空間の目・表の並べ替え・時の窓を捨て、期間・割り（表の開け閉め）・言語・絞りは保つ（本の「画面」の「源」）。源が castlist だけなら、切り替えは出さない。
- **URL の引数 `source` が増えた**: `#source=<名>` で、その源で開く（一覧に無い名・一覧が読めない時は castlist を読み、知らせの帯に訳を 1 行出す。一覧が読めなかった時は、読み直しで一覧が読めれば、その源に替える）。源を替えても URL は書き替えない（今までどおり `lang=` だけ）。
- **`data-` の欄が増えた**: `data-source`（今の源の名）・`data-sources`（切り替えに出す名。castlist だけなら空）・`data-sources-at`（切り替えの button の中心）。
- **源の名を出す字**: 読んでいる間・届かない時の題と訳・途中まで（時間の上限）の字は、読んだ源の名を出す（castlist の時は今までと同じ字）。外の源に届いたが server が答えを断った 502（`errors.source.type`・`invalid`・`mismatch`・`tooLarge`）は、「（源の名）の答えを読めません」の題と、「サーバーが（源の名）の答えを断りました（形・型・大きさ・問いとの照らしのどれか）」の訳。外の源の行が 0 なら「この期間に、（源の名）の行は有りません。」。
- **受け渡しの定めに、表と結びを足した**（t-uh32 の段 3-1）: 列の `entity`（何の鍵か）・手がかりの `joined`（名を付けた結び）・`/api/sources` の表の一覧の欄 `tables` の形を、本の「受け渡し」と JSON Schema に書いた。版は `hexascope/1` のまま。
- **castlist の出来事の表を足した**（t-uh32 の段 3）: `GET /api/frame?table=events` が、castlist の `ListEvents` を問いの窓（受けた時刻の `[from, to)`）で読み、出来事の frame（表 `events`。列は `time`・`actor`・`actorId`・`type`・`events`）にして返す。上限は 1 頁 1,000 行・20 頁・2 万行・読む全体 5 秒（使用量の 15 秒とは別の枠）で、越えれば `truncated`。castlist を読む順と並びは使用量の表と分け合う（同時に castlist を読むのは 1 つのまま）。`table` を書かないか `usage` なら今までの使用量の表。知らない表の名は 404 `NotFound`（`errors.table.unknown`）、形の悪い名は 400（本の「概要」の「出来事の表」）。
- **castlist の道でも引数 `table` を確かめる**: 前は castlist の道で `table` を読まなかった（外の源にだけ渡した）。今は `usage`・`events` のほかの名は 404（`errors.table.unknown`）、空の `table=` や英小文字・数字・`-` でない名は 400（`errors.source.table`）。画面は `table` を付けないので、画面の振る舞いは替わらない。
- **使用量の frame が少し増えた**: 列 `actorId` に `entity: "actor"`、手がかりに結び `usage-events`（使用量の表と出来事の表を席の id で結び、使用量の席をみな残す）。出来事の frame にも同じ結びを書く。値と列の並びは替わらない（例 `protocol/example-usage.json` も替えた）。
- **`/api/sources` の castlist の項に表の一覧 `tables` が増えた**: `[{"name": "usage", …}, {"name": "events", …}]`（初めが既定の表。`label` は `ja`・`en`）。外の源の項には書かない。
- **記録の行が増えた**: `/api/frame` が castlist を読み終えるたびに `castlist を読んだ`（`table=` 表・`pages=` 頁の数・`rows=` 行の数・`wait_ms=` 並んで待った長さ・`read_ms=` 読んだ長さ・`from=`・`to=`・`truncated_by=`）を 1 行（INFO）。castlist への重さは、この行で測る（本の「概要」の「castlist を読んだ記録」）。
- **画面が名を付けた結びを結ぶ**（t-uh32 の段 3-3）: 読んだ frame の手がかりの `joined` が在れば、左の盤の源の切り替えの下に「点の種類」の段（「源のまま」と結びの名）を出す（無ければ出さない。今までと同じ見え方）。**castlist だけでも、点の種類に「席ごとの使用量と出来事」（`usage-events`）が出る**（castlist の使用量の表が、出来事の表との結びを述べるため。選ぶと `?table=usage` と `?table=events` を読み、席で結ぶ）。表は `/api/sources` の `tables` で照らす。結びを選ぶと、結びの表を 1 つずつ同じ期間で読み（`/api/frame?source=<名>&table=<名>`。castlist は `source` を、既定の表は `table` を付けない）、読めた frame の上で結んで描く（覚えない）。結びを選んでいる間は源の切り替えを出さない。欄は結んだ点の列（鍵の列は `on` の名、ほかは `<表の番号>.<列の名>`）で、欄の名は列の名に表の名を添える。左の盤に結べなかった物の注（表ごとの鍵の無い行・相手の無い鍵）、右の盤に選んだ点の表ごとの素の行（3 行まで・「ほか n 行」）、知らせの帯に途中までの表を出す。表を読めない・鍵の列が無いなどで結べない時は描かず、訳を中央か帯に出す（本の「画面」の「点の種類」）。
- **URL の引数 `points` が増えた**: `#points=<結びの id>` で、その結びで開く（`#source=` は読み飛ばす。源の一覧の順に源の既定の表の手がかりから探し、みな読めた源のどれにも無ければ源のままで開いて帯に出す。読めない源が在って見つからなければ、結びのまま「（源）を読めず、結びを探しきれませんでした」と「もう 1 度」を出し、読み直しで探し直す）。0.17.0 から読み飛ばしていた `points=` を、結びの id として読むようになった（0.16.1 までの `points=issues`・`points=usage` の link は、源のままで開き、帯に 1 行出す）。点の種類を替えても URL は書き替えない。
- **`data-` の欄が増えた**: `data-kind`（`source`・`joined`）・`data-joined`（今の結びの id）・`data-kinds`（段に出す結びの id）・`data-kinds-at`（段の button の中心）・`data-unmatched`（表ごとの `<鍵の無い行>/<相手の無い鍵>`）・`data-raw-rows`（選んだ結んだ点の表ごとの素の行の数）・`data-join-failure`（結びを描けない訳の id。`read`・`entity`・`within`・`table`・`missing`・`unsearched`）。`data-rows` は、結んだ点では結んだ表の素の行の和。
- **源を作る人向けの説明**（t-uh32 の段 3-4）: 本の「源を作る」に、結びの選び方（`require`・`within`・だれが述べるか・同じ源の別の表・鍵の型）と、結びの確かめ方を足した。
- **画面: カテゴリの軸の区画を、帯と境の線で描く**（t-hht8）。カテゴリの軸（モデル・手伝いの種類など）は、点を名の周りに散らすので、目盛りの間にも点が在るように見えていた。名ごとの区画を、交互の薄い灰の帯と区画の境の線で描き、点がどの名に入るかを読めるようにした。
  - **空間**: 床と奥の 2 つの壁に描く（面ごとに塗るのは 1 本の軸）。区画 1 つが、既定の目と今の枠で 6 点より短い軸（名が数十〜数百ある席・課題など）には描かない。回しても寄っても替わらない（本の「画面」の「空間」の「点の位置」）。
  - **散布図**: カテゴリの軸の点も、空間と同じだけ名の周りに散らす（前は 1 本の線に重なっていた）。点の下に帯と境の線を描く。名の目盛りの字が出る軸（区画が横 60 点・縦 20 点より広い）にだけ描き、寄せて字が出ると帯も出る（本の「画面」の「部品」の「中央」）。点に指を乗せる・押す・選んだ点の枠は、どれも散らした所。
  - **軸の名に注**: カテゴリの軸は `X: モデル（名の周りに散らす）`・`横: モデル（名の周りに散らす）`（英語は `(jittered)`）。
  - **`data-` の欄が 2 つ増えた**: `data-bands`（空間で帯を描いた軸。`xy` など）・`data-scatter-bands`（散布図で帯を描いた軸）。
- **受け渡しの列に `term` が増えた**（t-4c67）: 列の意味を説明する用語の項の画面の URL（任意。版は `hexascope/1` のまま）。左の盤の欄の名の横の ℹ を押すと、選んだ欄の説明と「用語集で読む ↗」と host（無ければ「用語なし」）を出し、右の盤は用語の在る欄の値の下に link を出す。link は新しい tab で開き（opener と referrer を渡さない）、画面は先を読まない。受けるのは scheme が小文字の `http`・`https` で、host が ASCII の字だけの URL（[受け渡し](https://uraitakahito.github.io/hexascope/protocol.html) の「列」）。`data-` の欄に `data-terms`（割り当ての欄の用語の項）が増えた。
- **設定が 1 つ増えた**（t-4c67）: `HEXASCOPE_CASTLIST_GLOSSARY_URL`（任意。`http(s)://<host>[:<port>]`）。書くと、castlist の翻訳が列（最大の total input tokens・total input tokens の和・1 リクエストあたりの total input tokens・リクエスト数・入力・出力・cache 読み・cache 書きのトークン）に、用語集の道具（OpenMetadata）の項の URL を `term` で書き、画面の欄の ℹ と右の盤に「用語集で読む ↗」が出る。起きた時の行に `castlist_glossary=` が増えた（無ければ `-`）。使う時は `-e HEXASCOPE_CASTLIST_GLOSSARY_URL=http://127.0.0.1:8808` を足す（読むのは見る人のブラウザなので、host の口で書く）。
- **欄の名を揃えた（t-g663・t-mhus の決め）**: 文脈の長さ → 最大の total input tokens（英語 Max total input tokens）、回の数 → リクエスト数（Requests）、1 回あたりの金額 → 1 リクエストあたりの金額（Cost/request）。点の吹き出しの字も同じ。URL の鍵（`maxContext`・`turns`・`costPerResponse`）は替えていないので、前の link もそのまま開ける。
- **大きさの凡例の注**: 大きさの欄が束ねた点で足さない欄（最大の total input tokens など）なら「点の中の最大（足した値ではない）」、空間では「遠い点ほど小さく描く」を、凡例の下に薄字で出す。
- **欄の説明**: 源が frame の列に書いた説明（`description`）を、左の盤の欄の選びと大きさの凡例の名に指を乗せた時に出す。castlist の翻訳は、リクエスト数・1 リクエストあたりの金額・最大の total input tokens などに説明を書く。
- **欄を 2 つ足した（castlist 2.4.0 から）**: total input tokens の和（`totalInputTokens`。castlist が行ごとに出した和を足す）と、1 リクエストあたりの total input tokens（`totalInputTokensPerRequest`。和 ÷ リクエスト数の比。hexascope は値を持たない）。2.3.x の castlist では、2 つの欄は空になるだけ。呼ぶ側の crate（`crates/castlist-client`）と e2e・image の試験の相手を castlist 2.4.0 に留め直した。
- **欄の名「手伝いの種類」を「agent type」に替えた**（t-6j58。Product Manager の言葉: 「手伝いの種類を英語も日本語もagent typeに変更する計画を立ててください。」）: Claude Code の subagent の種類を、Claude Code の名（hooks の `agent_type`・写しの `agentType`）のまま、日本語の画面でも訳さずに agent type と書く（英語の画面はもとから Agent type）。表の絞りの案内の字と、本・注・試験の「手伝い」「本体」も subagent・main にした。列の名 `agent`・訳の鍵 `dim-agent` は替えていない。
- **agent type の解説の link も、opener を渡さずに開く**（t-6j58。t-4c67 の用語の link と揃えた）: 右の盤の「docs で読む ↗」「解説の頁 ↗」を、egui の link の開き方（`window.open(url, "_blank")`。opener を渡す）でなく、用語の項の link と同じ入口の開き方（`noopener,noreferrer`）で新しい tab に開く。link の上に指を乗せると URL を出す。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.19.0`。本の「動かす」の「版を上げる」）。用語集の link を出すなら `-e HEXASCOPE_CASTLIST_GLOSSARY_URL=…`（見る人のブラウザが開く host の口）を、外の源を使うなら `-e HEXASCOPE_SOURCES=…` を足す。どちらも書かなければ、設定は 0.18.0 と同じ。外の源を使うなら、行の上限ちょうどの castlist の答えと外の源の答えが重なった時の server の memory の山は 124〜136 MiB ほど（castlist だけは約 95 MiB。本の「概要」の「外の源」。container の上限に余りを見る）。起きた時の行の終わりに `castlist_glossary=`・`sources=` が増える。data が無いので、写しも移行も要らない。

## 0.18.0

画面が castlist の行を、受け渡しの frame（`hexascope/1`）で読むようにした版（t-uh32 の段 1-1〜1-8）。使用量の点の画面（散布図・空間・時の帯・表と字の絞り・手伝いの解説）・欄・URL の引数・`data-` の欄・設定（環境変数）・呼ぶ先の castlist の要る版（2.3.0 から）・口（8080）は 0.17.0 と同じ。

- **画面は `GET /api/frame` を読む**: server が castlist の使用量の行を、受け渡しの frame（表 `usage`）にして返す道を足し（読み方・窓・頁・上限・誤りは前の `/api/rows` と同じ）、画面はこれだけを読む。frame の形と決まりは、本の「受け渡し」に、源を作る人向けの手引きは「源を作る」に書いた。
- **`GET /api/rows` を消した**: 404 を返す。使っていた外の物があれば、`/api/frame` に替える（形は違う: 名の表への番号でなく、名を行ごとに書く）。答えの欄の `windows`・`castlistCalls`・`withoutCosts` も、どこにも無い（額の内訳の無い前の行は、今までどおり図と表に出さず、その数も書かない）。
- **名の同じ 2 つの席**（出し手の違うアクターが同じ名を持つ時）: 点は、今までどおり席の id で分かれる。色の凡例・軸の並び・絞りでは、1 つの名にまとまる（0.17.0 までは、同じ名が凡例と軸に 2 つ出た）。選びも id で引くので、2 つの点を別々に選べ、読み直しても選んだ点が入れ替わらない（`data-selected` の字は今の形のままなので、2 つの点は同じ字）。読み直しで選んだ点を引き直したら、`data-selected` の字も今の答えの点から作り直す（同じ id の席の名が替われば、今の名になる）。
- **空間のカテゴリの散らし**: 散らし（同じ名の点が 1 つ所に重ならないよう、番号の周りに少しずらす量）を、席の名でなく席の id を含む点の鍵から決めるようにした。この版に上げると、空間の点のずれ方が 1 度だけ替わる（後の読み直しでは替わらない）。名の同じ 2 つの席の点も、ずれ方が違う。
- **入口の URL の欄の引数**（`x`・`y`・`z`・`color`・`size` と `xscale`・`yscale`・`zscale`・`align`）: 初めの答えが届いたら、読んだ frame の列で読み直す（答えの前に人が割り当てを替えていれば、読み直さない）。使用量の frame では、読み直しても同じ。
- **memory の山が上がる**: 行の上限（10 万行）ちょうどの答えを返す間の server の memory の山は、前の `/api/rows` の約 42 MiB から、`/api/frame` で約 95〜98 MiB になる（名を行ごとに書くため。gzip した答えは約 2 MiB）。container の memory の上限を 128 MiB 以下にしている所では、上げる（試験 `rows_memory` は 150 MiB で止める）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.18.0`。本の「動かす」の「版を上げる」）。設定と起きた時の行は替わらない。data が無いので、写しも移行も要らない。

## 0.17.0

four-keys の表示を外す版（t-uh32。Product Manager の決め: four-keys は hexascope で役に立っていないので表示をやめる）。使用量の点の画面（散布図・空間・時の帯・表と字の絞り・手伝いの解説）・欄・`/api/rows`・呼ぶ先の castlist の要る版（2.3.0 から）・口（8080）は 0.16.1 と同じ。呼ぶ先の four-keys は要らなくなった。

- **画面から外した**: 点の種類「課題」（散布図・表・右の盤・callboard の課題の筋への link）・時の帯の下の週の数の行・左の盤の点の種類の切り替えと「記した物だけ」・`data-` の欄（`data-kind`・`data-four-keys`・`data-issues`・`data-issue`・`data-issue-link`・`data-issue-probe`・`data-weeks`・`data-recorded`・`data-inferred`）。URL の引数 `points=`・`recorded=` は、知らない名として読み飛ばす（前の link も使用量の点で開く）。
- **口を 1 つ外した**: `GET /api/four-keys` は 404。
- **`/api/config` の欄を 2 つ外した**: `fourKeys`・`callboardLink`（`agentDocs` だけが残る）。
- **設定を 2 つ外した**: `HEXASCOPE_FOUR_KEYS_URL`・`HEXASCOPE_CALLBOARD_LINK_URL`。読まないだけで、書いてあっても起きる。起きた時の行から `four_keys=…`・`callboard_link=…` が消えた（`hexascope <版> listen=… castlist=… agent_docs=…`）。
- **呼ぶ側の crate `crates/four-keys-client/` と定義 `model/four-keys/` を外した**。e2e と `ci/smoke-image.sh` は four-keys を起こさない。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.17.0`。本の「動かす」の「版を上げる」）。起こす行の `-e HEXASCOPE_FOUR_KEYS_URL=…`・`-e HEXASCOPE_CALLBOARD_LINK_URL=…` は消す（残っても起きる）。data が無いので、写しも移行も要らない。

## 0.16.1

初めの週のリードタイムとリードタイムの字を直す版（t-9gxu）。欄・`/api/rows`・URL の引数・設定・呼ぶ先の要る版（castlist 2.3.0・four-keys 0.1.1）・口（8080）は 0.16.0 と同じ。動かし方: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.16.1`。本の「動かす」の「版を上げる」）。

- **初めの週のリードタイムが少なめに出るのを直した**（t-9gxu）: `/api/four-keys` は `ListChanges` の `from` だけを問いの `from` の 4 週前に広げて読む（`GetMetrics` の 2 度と答えの `from`・`to` は問いのまま。広げた分のうちデプロイも窓の前の変更は捨て、変更の上限 20,000 は残りの数に掛かる）。窓の前に merge して窓の内にデプロイした変更も、週の数の行のリードタイムに入る。課題の点に入れる変更は、今までどおり merge の時が期間の内の物だけ。
- **リードタイムの字を読みやすくした**（t-9gxu）: 1 時間未満は「29 分」（0 分は「1 分未満」）・48 時間未満は「1.5 時間」・その先は「3.6 日」（英語は min・h・d。単位は丸めた後の値で決める。callboard と同じ決まり）。週の数の行・点の吹き出し・表・右の盤。呼ぶ先の要る版と動かし方は 0.16.0 と同じ。

## 0.16.0

four-keys（開発の 4 つの数）を読む中継と設定を足す版（t-9gxu）。server の側（段 H1）と、画面の課題の点（段 H3a）と、週の数の行と「記した物だけ」（段 H3b）。欄・`/api/rows`・URL の引数・呼ぶ先の castlist の要る版（2.3.0 から）・口（8080）は 0.15.0 と同じ。

- **口が 1 つ増えた**: `GET /api/four-keys?from&to`。four-keys の `ListChanges`・`GetMetrics`（既定と `recordedOnly=true`）の 3 つを同じ `from`・`to` で並べて読み、変更（`repo`・`number`・`issueKey`・`leadTimeHours`・`mergedAt`・`deployedAt`）と repo・週ごとの数（デプロイ・障害・推し量りの障害・記した物だけのデプロイと障害）を写して返す。覚えない。聞く先が無ければ 404、聞けなければ 502、込んでいれば 503。変更は 20,000 までで、越えれば `truncated`。
- **`/api/config` に欄が 2 つ増えた**: `fourKeys`（four-keys に聞く先が在るか）・`callboardLink`（callboard への link の頭）。
- **設定が 2 つ増えた**（どちらも任意）: `HEXASCOPE_FOUR_KEYS_URL`（four-keys に聞く先。`http://<host>:<port>`）・`HEXASCOPE_CALLBOARD_LINK_URL`（既定 `http://127.0.0.1:8803`）。起きた時の行に `four_keys=…`・`callboard_link=…` が増えた。
- **呼ぶ先の four-keys は 0.1.1 から**（定義を v0.1.1 の tag から取り、呼ぶ側の crate `crates/four-keys-client/` を作った）。four-keys を読まないなら、要らない。
- **課題の点と週の数の計算**（t-9gxu の段 H2。画面は下の段 H3a・H3b）: 芯（`crates/core`）に、席の課題の Key（名の表の値を `.` の前で切る。`/api/rows` は変えない）で額と four-keys の変更を結ぶ計算と、週ごとに repo を足す計算（推し量りのデプロイ・変更障害率の出し直し・リードタイムの中央・端の週の「途中」）を足した（本の「画面」の「課題の点と週の数（計算）」）。
- **点の種類「課題」**（t-9gxu の段 H3a）: 左の盤の頭に点の種類の切り替え（使用量・課題）。課題は、`/api/config` の `fourKeys` が真で、`/api/four-keys`（行と同じ期間で読む）を読めた時だけ選べる（設定が無い・読めない時は訳を出す）。課題の点は、散布図（既定は横 = リードタイムの中央（log）・縦 = 額（log）・大きさ = 変更の数。吹き出しに Key と 4 つの欄）と、課題の欄の表（Key・変更の数・リードタイム・額・repo）に出し、空間には出さない（訳の字）。時の窓と絞りは掛けない。選びは課題の Key で、使用量の点の選びとは別に残る。右の盤に選んだ課題の中身・変更の一覧・callboard の課題の筋への link（`<callboardLink>/messages/tasks/<Key>`）。左の盤に結べなかった額と変更の 1 行・額の注・変更が上限で切れた時の印。URL の引数 `points=issues`。`data-` の欄に `data-kind`・`data-four-keys`・`data-issues`・`data-issue`（本の「画面」の「課題の点」）。
- **週の数の行と「記した物だけ」**（t-9gxu の段 H3b）: 時の帯の下（時の帯の高さ 72 は替えない）に、four-keys を読めた時だけ、週ごとの数の行（`W48 デプロイ 164（推 12）・変更障害率 5%（推し量り 9）・リードタイム 0.5 時間`。端の週は「（途中）」。推し量りを含む数は黄で、字でも書く。額と復元時間は出さない。週が多ければ行の内で横に送り、初めはいちばん新しい週）。点の種類に依らず出る。左の盤に「記した物だけ」（four-keys を読めた時だけ）: 週の数の行を `recordedOnly=true` の数で描く（課題の点は替わらない）。URL の引数 `recorded=1`。`data-` の欄に `data-weeks`・`data-recorded`・`data-inferred`・`data-issue-link`・`data-issue-probe`。推し量りの差が負の時の数は画面に出さない（本の「画面」の「週の数の行」）。
- **ブラウザの試験と image の確かめに本物の four-keys**（t-9gxu の段 H3b）: e2e は出した版の four-keys-server を起こし（`HEXASCOPE_E2E_FOUR_KEYS`。CI は `ci/four-keys-binary.sh` が image から取り出す）、見本を置いて課題の点・週の数の行・callboard の link を見る。`ci/smoke-image.sh` は four-keys の image を同じ network に起こし、`/api/config` の `fourKeys`・`/api/four-keys` の 200 と、four-keys を止めた時の 502 を見る。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.16.0`。本の「動かす」の「版を上げる」）。four-keys を読む時は、起こす行に `-e HEXASCOPE_FOUR_KEYS_URL=http://four-keys.box:8080` を足す（本の「動かす」の「起こす」）。書かなければ 0.15.0 と同じ。data が無いので、写しも移行も要らない。

## 0.15.0

「手伝いの種類」の値（`main`・`general-purpose`・`Explore`・`fork` など）の意味を、点の吹き出しと右の盤に出す版（t-fz5e）と、内訳の無い前の行の数の帯を消した版（t-p39f）。hexascope はデータを持たない（Product Manager の決まり）ので、解説の文は roster の docs の頁「手伝いの種類」が持ち、画面がその `agents.json` を開いている間だけ読む。欄・`/api/rows`・URL の引数・呼ぶ先の castlist の要る版（2.3.0 から）・口（8080）は 0.14.0 と同じ。

- **手伝いの種類の解説**（#51）: 点の吹き出し（散布図・空間）の「モデル ・ 手伝いの種類」の下に要約 1 行、右の盤に要約と「docs で読む ↗」（その種類の節を新しい tab で開く）、色の凡例（手伝いの種類の時）の名の hover に要約。docs に無い名は「docs に解説なし」と「解説の頁 ↗」。英語の画面では、要約は docs の日本語のまま、link の字に「(Japanese)」。読めない時・設定が無い時は、今までどおり名だけ。
- **設定が 1 つ増えた**: `HEXASCOPE_AGENT_DOCS_URL`（任意。8804 では `https://uraitakahito.github.io/roster/agents.json`）。`https` の URL で、host は小文字、path の字を限る。書かなければ解説を出さないだけ。
- **口が 1 つ増えた**: `GET /api/config`（`{"agentDocs": <URL か null>}`）。画面が設定を読む。`data-` の欄に `data-docs`（`off`・`loading`・`ready`・`failed`）。
- **CSP**: 設定が在る時だけ、`connect-src` にその URL 1 つを足す（画面が GitHub Pages から直に読む）。ほかは 0.14.0 と同じ。
- **帯を消した**（#52。t-p39f。Product Manager の言葉「…という表示は不要です。削除してください。」）: 0.14.0 で足した「金額の内訳の無い前の行 N 行（castlist 2.3.0 より前に送った行）は、図と表に出していません。」を出さない。前の行を読まない振る舞いは 0.14.0 のまま。数は `/api/rows` の `withoutCosts` に残す（画面は使わない）。
- **動かし方**: image の版を替え、起こす行に `-e HEXASCOPE_AGENT_DOCS_URL=https://uraitakahito.github.io/roster/agents.json` を足して起こし直す（本の「動かす」の「起こす」・「版を上げる」）。data が無いので、写しも移行も要らない。

## 0.14.0

金額の内訳を、hexascope が値段の表で按分する形から、castlist 2.3.0 が持つ内訳を写すだけの形に替える版（t-p39f。Product Manager の決まり「hexascope はデータを持たない」）。欄（cache 読みの金額 (USD) など 4 つ）・URL の引数・`data-` の欄は 0.13.1 と同じ。設定（環境変数）・口（8080）も同じ。

- **呼ぶ先の castlist は 2.3.0 から**（使用量の行の額の内訳の 5 つの欄）。内訳は、roster が回ごとに値段の表で計算して送る（Haiku の長い文脈の割増も回ごとに掛かるので、内訳はぴったり）。castlist 2.1.0〜2.2.x に向けると、どの行も内訳が無いので、図と表は空で、帯だけが出る。
- **値段の表を持たない**: `crates/core/src/price.rs`（値段の表・按分・見張り）を消した。`/api/rows` の `unpricedModels`・`mispricedModels` と、2 つの知らせの帯（値段の表に無い model・値段の表が古いかもしれない model）も消した。
- **前の行は出さない**: 内訳の無い行（castlist 2.3.0 より前に送った行）は読まず、数を `/api/rows` の `withoutCosts` に書き、帯「金額の内訳の無い前の行 N 行（castlist 2.3.0 より前に送った行）は、図と表に出していません。」で知らせる（Product Manager の答え: 案 1）。castlist の行は消さないので、callboard の使用量の画面は今のまま。替えた日は点が少なく、31 日で前と同じ数になる。
- **動かし方**: 8802 を castlist 2.3.0 にしてから、image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.14.0`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。

## 0.13.1

画面の小さな崩れと分かりにくさを直す版（t-fhn5。0.12.0 の残り 2 つと、0.13.0 の調べと残りで見つけた物）。欄・`/api/rows`・URL の引数・`data-` の欄・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.13.0 と同じ。

- **空間の箱と軸の名**: 上の行（3 本の軸の名と「1 マス」の値）が枚より長いと（900 ほどの窓で名の長い欄）、枚の枠が右へ広がり、箱と軸の端の名が右の盤の下で切れていた。上の行を折り返し、箱を描く枠を枚の内に限る。軸の名は、描く枠の外へはみ出す分を内へ寄せ、寄せた名どうしが重なれば横へずらす。「原点」の字は、原点が枠の内に写る時だけ寄せる。上の行が折り返した時は、操作の字を出さない。
- **狭い窓の上の帯**: 0.12.0 では窓の幅 700 以上を見込み、それより狭いと言語の切り替えが左の部品に重なった。入らなければ、今の言語でない名だけにし、それも入らなければ名（hexascope）を落とし、それでも入らない窓（日本語で 540 ほどより狭い）では「読み直す」の後ろに並べる（窓の外へ出る分は切れる）。どの幅でも重ねない。
- **そろえる軸の注**: 人がそろえて、値段の付くトークンの欄（入力・出力・cache 読み・cache 書き）が潰れた時は、`・Y は 1/90 に潰れる` の次の行に、潰れた軸の差は小さく見えるが、トークンの値段は欄で違うので金額への効きまで小さいとは限らないこと（見るには、その軸のチェックを外す）を書く（日本語と英語）。
- **欄の選びの一覧**: 18 の欄を 1 列に並べると、一覧に収まらずに巻いた。欄の単位で 3 つの列（時刻と名・金額・量）に分けて並べる（6 行。巻かない）。
- **右の盤（選んだ点）**: 長い名と長い値で、盤の端を越えて窓の端で切れた。名の列をいちばん長い名の幅（盤の 55% まで）に限り、値は残りの幅で折り返す。窓が低い時は巻く。
- **点の吹き出し**: 左へ返した時に枚の左の端を越えれば、右へずらす（日本語の吹き出しの左が切れた）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.13.1`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.13.0

金額の内訳を、量（トークン）でなく額（USD）で読めるようにする版（t-p39f。Product Manager が選んだ「欄を足す」・欄の名の組 1「… の金額 (USD)」・計算する所は hexascope）。呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.12.0 と同じ。

- **欄を 4 つ足した**: 「cache 読みの金額 (USD)」「cache 書きの金額 (USD)」「出力の金額 (USD)」「入力の金額 (USD)」（英語は Cache read cost (USD) など。id は `cacheReadCost`・`cacheWriteCost`・`outputCost`・`inputCost`）。単位は USD なので、金額・1 回あたりの金額と同じ尺度にそろえられる。既定は log の軸で、下の端は 0.000001 ドル。表・右の盤・点に指を乗せた時の枠にも出る。
- **額の内訳の作り**: server が、roster の値段の表の写し（`crates/core/src/price.rs`）で、行の金額を 4 つに割り振る（整数の按分で、4 つの和は金額にぴったり合う。ただし値段の表に無い model の行は 4 つとも 0 で、和は合わない）。Haiku 5.5 の長い文脈の割増が 1 行に混ざる時だけ、割合は目安。
- **`/api/rows`**: `rows` に `cacheReadCostMicroUsd`・`cacheWriteCostMicroUsd`・`outputCostMicroUsd`・`inputCostMicroUsd`、答えの頭に `unpricedModels`（値段の表に無い model）・`mispricedModels`（値段の表の額が記録の額に合わない model）を足した（本の「概要」の「額の内訳」）。
- **知らせの帯**: 値段の表に無い model と、値段の表が古いかもしれない model を知らせる。
- **表の並べ替え**: 新しい欄で並べると、その額の順に並ぶ（欄ごとの腕を書き切った）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.13.0`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.12.0

画面を日本語と英語の 2 つで出す版（HEXASCOPE-5。Product Manager が選んだ「画面だけを Fluent の訳の file で訳す」・「初めはブラウザの言語に従い、上の帯で切り替える」）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.11.0 と同じ。

- **言語**: 初めの言語は、URL の `#lang=ja`・`#lang=en` があればそれ、無ければブラウザの言語（`ja` で始まれば日本語、ほかは英語）。決めるのは入口の `boot.js`（`<html lang>` に書く）。
- **切り替え**: 上の帯の右の端に「日本語」「English」。押すと、その場で字が替わる（読み直さない。欄の割り当て・選んだ点・空間の目・時の窓・絞りは保つ）。替えた時だけ、`<html lang>` と URL の `#` の `lang=` を書き替える（ほかの引数はそのまま。戻るの履歴は増やさない）。選んだ言語は覚えない。
- **英語の字**: 左の盤（幅 236）と上の帯（高さ 40）は替えず、短い字を選んだ。数え上げは複数形（`1 row`・`5 rows`）。名の無い印は英語では「(none)」（答えの値と絞りは今までどおり）。数・金額・時刻の形は言語で替えない。画面を起こせない時の字も、選んだ言語で出す。
- **上の帯の狭い時**: 言語の切り替えを足した分、狭い窓（900 ほど）では、読めた時刻を落として行と点の数だけを出す（それも入らなければ出さない）。「読み直す」に重ねない。窓の幅は 700 以上を見込む。
- **URL の引数** `lang`（`ja`・`en`）と、**`data-` の欄** `data-lang` を足した。
- **作り**: 画面の字を訳の file（`crates/app/locales/ja.ftl`・`en.ftl`。Fluent）に移し、鍵で引く（`fluent-bundle`・`unic-langid` を足した。画面の wasm は 1.5% ほど大きくなる）。芯（`crates/core`）は画面の字を持たなくなった。訳の抜け・余り・変数の食い違い・英語のはみ出しは試験が見る（本の「開発」の「画面の字」）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.12.0`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.11.0

同じ単位の軸の 1 マスの値が軸ごとに大きく違い、傾きや距離を読み違えるのを直す版（HEXASCOPE-4。Product Manager が選んだ「そろえる軸のチェック」と、既定は「そろえて始める」）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.10.0 と同じ。

- **同じ尺度にそろえる軸**: 左の盤の軸の選びの下に「同じ尺度にそろえる軸」の X・Y（空間は X・Y・Z）のチェック。単位（トークン・USD・回）と刻み方（log・等間隔）がどちらも同じ数の軸だけをそろえられ、そろえた軸は 1 単位（log なら 1 桁）を同じ長さに描く。そろえられない軸のチェックは灰で、指を乗せると訳（単位が違う・刻み方が違う・数の欄でない）。チェックの下に状態の 1 行（`X : Y = 1 : 1` など）。
- **既定はそろえて始める**: 人がチェックに触る前は、そろえられる軸をみなそろえる。ただし、そろえると潰れる軸（座標の幅が、いちばん広い軸の 1/20 より狭い。log は桁の数で比べる）は外し、2 本残らなければそろえず、状態の行に訳（「そろえると X が 1/500 に潰れるので、伸ばしています」）を書く。人がチェックを押せば、その画面は人の選びを保つ（軸の欄を替えると既定に戻る）。今の初めの割り当て（時刻 × 金額・モデル × 役割 × 出力トークン）には、そろえられる軸が無い。
- **散布図**: そろえた時は、範囲を広げて縦横の比を合わせる（点は切れない。値の無い所が空く）。log どうしは、縦 = 横 × 10 の冪の比の線（点線）と「× 1/100」の字。等間隔の目盛りは、字が濃く出る間（横 80・縦 30 点以上）のいちばん細かい 1・2・5 の刻みに置き、そろえた等間隔どうしは刻みを 1 つにする。
- **空間**: そろえた軸の箱の辺を、1 単位が同じ長さになるように決める（どの辺も 0.10.0 の箱より長くしない）。そろえを替えても回した向きは保つ。そろえた等間隔どうしは目盛りの刻みを 1 つにする。
- **軸の名に 1 マスの値**: 散布図は `横: 回の数　1 マス = 50`・`縦: 出力トークン　1 マス = 10 倍`、空間は `X: 回の数（1 マス 50）`。
- **URL の引数** `align`（`xy`・`xyz`・空。`view` で開く画面に効く）と、**`data-` の欄** `data-align`・`data-align-note`（`aligned`・`free`・`squashed`・`none`）を足した。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.11.0`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.10.0

表が場所を取って図が小さくなるのを直す版（HEXASCOPE-2。Product Manager が選んだ案 A「表をしまう」）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.9.0 と同じ。

- **表をしまう・出す**: 表の枚の頭（絞りの欄の左）に「▼ しまう」。押すと表の枚を隠し、図が空いた所まで伸びる（1280×720 の窓で、散布図の箱は高さ 390 から 550 ほどに）。しまっている間は、時の帯の上に、しまった帯（「▲ 表を出す」・絞りの欄・点の数）を出す。「▲ 表を出す」で、しまう前の広さに戻る（境の線を引いて替えた広さも）。
- **開いた時は、表をしまって始める**（前は、下 3 分の 1 に表を出して始めた）。しまっているかは、割りと同じく覚えず、URL にも書かない。
- **絞り**: しまっている間も、しまった帯の絞りの欄で絞れる（表の枚の上の欄と同じ字・同じ働き。URL の `filter` も、こちらに入る）。
- **`data-` の欄**: `data-sheet`（`open`・`shut`）を足した。`data-panes` は、しまった表を含まない（初めは `scatter`、`#view=space` なら `space`。前は `scatter,table`・`space,table`）。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.10.0`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.9.0

選べる欄に「1 回あたりの金額 (USD)」を足す版（t-jyst。Product Manager の答え「hexascope でも 1 回あたりのコストを見たい」）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.8.0 と同じ。

- **欄「1 回あたりの金額 (USD)」**（id `costPerResponse`）: 点の金額 ÷ 点の回の数（回は AI（model）の返事 1 つ）。X・Y・Z の軸・色・大きさ・表の列に選べ、選びの並びは金額の隣。既定は log の軸で、下の端は 0.0001 ドル（安い model の 1 回は 0.001 ドルを下回るため。金額は 0.001 ドルのまま）。目盛りの字は `$0.0005` の形、点の字は小数 3 桁（`$0.106`。0.001 ドルより小さければ 4 桁）。回の数が 0 の点（castlist の行では起きない）は値が無く、字は「—」。
- **点の枠と右の盤**: 金額と回の数の行に「1 回 $0.122」を足した。
- **表**: 列が 14 になった。1 回あたりの金額で並べると、割った値の順（回の数が 0 の点は、いちばん小さい）。
- **URL の引数**（`#x=costPerResponse` など）と **`data-` の欄**（`data-x="costPerResponse"` など）に、新しい id が入る。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.9.0`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.8.0

数の欄の軸ごとに、log と等間隔（リニア）を選べるようにする版（HEXASCOPE-1 の段 2）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.7.0 と同じ。

- **軸の刻み方の選び**: 左の盤の、数の欄の軸（散布図の X・Y、空間の X・Y・Z）の選びの下に「log」「等間隔」の button。初めは欄の既定（金額・トークン・回の数は log、文脈の長さは等間隔）。選びは画面ごと・軸ごとに持ち、その軸の欄を選び替えると、新しい欄の既定に戻る。散布図では刻み方を替えると図の範囲が初めに戻り、空間では回した向きを保つ。色と大きさは、いつも欄の既定の刻み方。
- **等間隔の軸**: 値をそのまま座標にし、0 も下の端に寄せない。軸の幅は、log と同じく点のいちばん小さい値から（0 から始めない。空間の原点は、等間隔でも値 0 の所ではない）。目盛りの字は、刻みを書き分けられる細かさまで書く（10〜14 を 0.5 ごと → `10.5`、$1.00〜$1.10 に寄せた 0.01 ごと → `$1.01`）。金額の負の座標（散布図の下の余白）は `-$0.5` の形。
- **1 より小さい数の字**: 小数 3 桁でなく、頭の数字から 3 桁まで書く（`0.0015`。凡例の両端の字も同じ書き方になる）。
- **URL の引数** `xscale`・`yscale`・`zscale`（`log`・`linear`）と、**`data-` の欄** `data-x-scale`・`data-y-scale`・`data-z-scale` を足した。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.8.0`。本の「動かす」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.7.0

log の軸から値を読み取りやすくする版（HEXASCOPE-1 の段 1）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.6.0 と同じ。

- **log の軸の細かい目盛り**（散布図も空間も同じ決まり）: 10 倍ごとの線と字に、その間の細い線を足す。見えている幅が 4 桁まではどの 2〜9 倍にも、8 桁までは 2 倍と 5 倍だけ、越えれば 10 倍ごとだけ。字は 10 倍・2 倍・5 倍に書き（1 桁より狭い幅は 1〜9 倍のどれにも）、3・4・6〜9 倍は線だけ。字の出る目盛りが 2 つに満たない狭い幅は、前と同じ刻み。
- **散布図の log の軸の細い線**: 前は 1 桁を 10 等分した所（1.26 倍ごと）に引いていて、2 倍・5 倍の所に無かった。上の 2〜9 倍の線に替えた。
- **空間の等間隔の軸（文脈の長さ）**: 幅を 4 つに割った所（`56.2k`・`143.8k` のような半端な数）でなく、1・2・5 の刻みの切りのよい数（10 本まで）に置く。空間の log の軸の 10 倍でない所の線は、格子の線より薄く描く。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.7.0`。本の「動かす」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.6.0

空間（3D）で、原点の位置と、どの辺が X・Y・Z 軸かを見分けやすくする版（t-7zkv）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.5.0 と同じ。

- **原点の印と軸の色の矢**: 原点（3 本の軸が始まる角。どの軸も欄の幅の下の端が写る所で、値 0 の所ではない）に白い丸と「原点」の字。そこから出る 3 本の辺を、軸の色（X = 青・Y = 緑・Z = 黄）の太い線と矢じりで描き、矢の先に `X モデル` の形の軸の名を置く。名は原点の辺に留めるので、回しても別の辺へ跳ばない（前は、目から見て手前の辺の端に「X」「Y」「Z」だけを置いたので、回すと跳んだ）。
- 描く順: 濃い軸の矢は目盛りの線の後・目盛りの字と点の前。点の後に 45% の矢を重ね（点に隠れた矢の向きも見える）、原点の丸・「原点」の字・軸の名を描く（字の下に地を薄く敷く）。
- `data-` の欄に `data-origin`（空間の原点の丸の中心）を足した。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.6.0`。本の「動かす」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.5.0

名を usagescope から hexascope に替える版（t-m4pw）。画面の振る舞い・`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・口（8080）は 0.4.0 と同じ。

- **名を替えた**: repo は `uraitakahito/hexascope`、image は `ghcr.io/uraitakahito/hexascope`（0.4.0 までの `ghcr.io/uraitakahito/usagescope` からは出さない）、本は https://uraitakahito.github.io/hexascope/ 。package は `hexascope`（server）・`hexascope-app`・`hexascope-core`、binary は `hexascope-server`（image の中は `/hexascope-server`）。画面の file は `/hexascope.js`・`/hexascope_bg.wasm`、許しの文は `/licenses/hexascope-web.third-party.txt` など、画面の題は「hexascope」。
- **設定（環境変数）の名を替えた**: `USAGESCOPE_LISTEN` → `HEXASCOPE_LISTEN`、`USAGESCOPE_CASTLIST_URL` → `HEXASCOPE_CASTLIST_URL`。前の名は読まない（`HEXASCOPE_CASTLIST_URL` が無ければ、訳を出して起きない）。
- **動かし方**: container の名を `hexascope` にし、image と環境変数の名を替えて起こし直す（`container run -d --name hexascope -p 127.0.0.1:8804:8080 -m 200M -c 1 -e HEXASCOPE_CASTLIST_URL=http://castlist.box:8080 ghcr.io/uraitakahito/hexascope:v0.5.0`。本の「動かす」）。host の口（`127.0.0.1:8804`）は同じ。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.4.0

image と画面に、配る時に添える許しの文を置く版（t-p9jg）。画面の振る舞い・`/api/rows`・呼ぶ先の castlist の要る版・設定（環境変数）は 0.3.0 と同じ。

- **image に `/licenses` を足す**: server の binary と画面の wasm に入る第三者の crate の一覧と許しの文（`usagescope-server.third-party.txt`・`usagescope-web.third-party.txt`。image の build の段で cargo-about が `Cargo.lock` から作る）・Rust の std とその依存（`rust-std-COPYRIGHT.html`）・static に入る musl libc（`musl-COPYRIGHT`）・LICENSE の file も authors も持たない crate の著作権の行（`third-party-holders.txt`）・usagescope 自身の MIT（`usagescope-LICENSE`）。前は、MIT・BSD-3-Clause・OFL-1.1（egui の font）などが求める許しの文を、image にも画面にも添えていなかった。image の layer は 1 枚から 2 枚になる。
- **新しい道 `GET /licenses/<名>`**: browser に届く物（画面の wasm）の許しの文を返す: `usagescope-web.third-party.txt`（`text/plain`）と `rust-std-COPYRIGHT.html`（`text/html`。画面より狭い CSP `default-src 'none'` を付ける）。ほかの名は 404。image の `/licenses` の file を読むので、image の外（手元の `cargo run`）では 404。入口の HTML の右下の隅に、一覧への link を置いた。
- 守りの層は、道が自分で CSP を付けた HTML の答えには、画面の CSP を重ねない（`/licenses/rust-std-COPYRIGHT.html` のため。ほかの答えは前と同じ）。
- **動かし方**: 変わらない（image を `ghcr.io/uraitakahito/usagescope:v0.4.0` にして起こし直す。設定・口・data は 0.3.0 と同じ。data が無いので、写しも移行も要らない）。

## 0.3.0

時の窓と再生・画面の割り・表を足した版。下の時の帯で窓を引いて時の一部だけを明るく出し、再生で窓を流して時の動きを見る。中央は散布図・空間・表の 3 枚に割り、表で点を並べ替えて図と行き来する。字で絞れる。5 万行（4.9 万点）でも、空間を回す・再生とも 60 枚/秒（1 枚の仕事 2〜3 ms。手元の Chrome で測った）。

- **止める合図の受け口を、待ち受ける前に作る**（t-q4kd）。前は起きた行を出した後に作ったので、起きた行を見てすぐ送った SIGTERM で殺されることがあった（Linux で 1200 回中 3 回）。
- **時の帯**（散布図と空間の下）: 期間を棒に分けた金額（USD）と、時の窓と、再生の ▶/■。帯の上で引いて窓を作る・窓の中を引いて動かす・端を引いて端を動かす・2 度押しか Esc で外す。▶ か Space で、期間を 20 秒で渡る速さで窓を進め、終わりで止める。窓の外の点は、どちらの図でも灰で薄く描き、指を乗せても枠を出さず、押しても選ばない（前に選んだ点は残す）。空間の GPU は、点ごとの時刻と、毎枚の窓の値で内外を決めるので、窓を動かしても点を送り直さない。読み直しでは窓を保ち（期間の外へ出た分は縮める）、期間の選び替えでは外す。
  - 入口の URL の `#` の引数に `window`（`<始め>/<終わり>`。RFC 3339）と `play`（`1` で再生）を足した（例 `/#view=space&window=2026-11-27T00:00:00Z/2026-11-28T00:00:00Z&play=1`）。
  - `data-` の欄に `data-window`・`data-playing`・`data-inside`（窓の内の点の数）・`data-probe-outside`（窓の外のいちばん手前の点の中心）を足した。`data-probe` は、窓の内のいちばん手前の点にした（窓が無ければ今までどおり）。
  - Esc は、窓が在れば窓を外し、選びは外さない（窓が無ければ、今までどおり選びを外す）。Space と Esc を画面が取るのは（選びを外す Esc も）、部品に focus が無く、選びが開いていない時だけ。
  - 窓の外の灰の点は、空間でも奥の点を隠さない（GPU でも深さを書かない）。
- **画面の割り**: 中央を、散布図・空間・表の 3 枚に割った（egui_tiles）。初めは、上（3 分の 2）に散布図と空間の tab、下（3 分の 1）に表。tab を引いて左右・上下に並べ、境の線で広さを替えられる。割りは覚えない（開き直すと初めの割り）。
  - 左の盤は「最後に触った図」（枚の中を押すか、tab を押した図）の割り当てを替える（図がどれも見えなければ「図が見えていない」）。空間の印（`data-z`・`data-drawn`・`data-probe` など）は、空間の枚が見えている時に書く（`data-selected` は、下の「表と絞り」のとおり、選んでいればいつも書く）。`data-view` は、この図を書くように意味が替わった。`data-panes`（見えている枚）を足した。
  - 依存に `egui_tiles`（0.18。画面の wasm だけ）。
- **表と絞り**: 表の枚に、点（まとめた行）の一覧を出した（時の窓の内で、絞りに合う点。13 の欄。初めは金額の大きい順、欄の名を押して並べ替え）。行を押すと点を選び、空間で選ぶと表がその行まで巻く。表の上の「絞り」の欄（モデル・役割・課題・席・手伝いの種類の名。大文字と小文字は見ない。「（無し）」には合わない）に合わない点は、図にも表にも出さない（軸と並びは作り直さない）。入口の URL の `filter` が効くようになった。
  - `data-` の欄に `data-listed`・`data-filter` を足した。`data-inside` は、窓の内で絞りに合う点の数に、`data-drawn` は、絞りに合わない点を数えないようにした。
  - 絞りは、名を欄ごとに 1 度だけ小文字にして引く（前は、点ごとに 5 つの名を小文字にしていた）。
  - 選びは画面に 1 つ: 散布図の点を押しても選ぶようにし、散布図でも選んだ点に枠を描く。右の盤は、選んでいる時と空間が見えている時に出し、`data-selected` は選んでいればいつも書く。Esc は、どちらの図でも選びを外す。
  - 依存に `egui_table`（0.11）。

- **呼ぶ先の要る版**: 変わらない（castlist は 2.1.0 から）。
- **動かし方**: 変わらない（image を `ghcr.io/uraitakahito/usagescope:v0.3.0` にして起こし直す。設定・口・data は 0.2.0 と同じ。data が無いので、写しも移行も要らない）。

## 0.2.0

3D の空間の画面を足した版。散布図（2D）に加えて、X 軸・Y 軸・Z 軸・色・大きさの 5 つの欄を選んで、回せる空間で見る。空間の点は GPU で描く。時の窓・表は、まだ無い。

- **3D の空間の計算**（芯。画面はまだ変わらない）: 目（向き・距離）とその行列・点を画面に写す・指に近い点を選ぶ・欄の割り当てから点の 3D の位置を作る（カテゴリの欄の散らしは、点のまとめの鍵の字から決め、読み直しで行が増えても替わらない。箱の中の位置そのものは、帯の順と軸の幅が答えに依るので、読み直しで動きうる）・軸の目盛りと、重なる字の間引き。
- **空間の画面**（3D）: 上の帯で「散布図」と「空間」を切り替える。空間は X 軸・Y 軸・Z 軸・色・大きさの 5 つの欄（初めは モデル・役割・出力トークン・金額・回の数）で、軸の箱と格子・3 本の軸の目盛り（重なる字は間引く）を egui の Painter で、点（遠い点ほど小さい）を GPU で描く（下の「空間の点を GPU で描く」）。引いて回す・輪で寄る・2 度押して目を戻す・点に指を乗せると中身の枠・押して選ぶと右の盤に中身。
  - 欄の割り当ては画面ごとに持つ（行き来しても、それぞれの画面で選んだ割り当てが残る）。
  - 空間の目は、空間の欄を替えた時だけ既定に戻し、読み直しと期間の替わりでは保つ（散布図の範囲は、今までどおり答えごとに戻す）。
  - 選んだ点は、まとめの鍵（席・10 分の枠・モデル・手伝いの種類）で持つ。読み直しで点の並びがずれても同じ点を選んだまま、その点が無くなれば選びを外す。
  - `data-` の欄に `data-view`（`scatter`・`space`）・`data-z`・`data-selected`・`data-renderer`（ブラウザでは `gpu`）・`data-drawn`（描いた点の数）・`data-probe`（いちばん手前に描いた点の中心）を足した。`data-x` などは、今の画面の割り当て。
  - 入口の URL の `#` の引数に `view`（`scatter`・`space`）と `z` を足した（例 `/#view=space&z=turns&x=role`）。`x`・`y`・`color`・`size` は、`view` で開く画面の割り当てに効く。
- **空間の点を GPU で描く**（WebGPU。使えなければ WebGL2）: 点を GPU に送るのは答えか割り当てが替わった時だけで、目を回す間は目の行列だけを送る。5 万行（4.9 万点）でも、回し続けて 60 枚/秒（点も egui の Painter で描いた時は 15〜20 枚/秒。どちらも、点の重なりを描く順に依らなくした 2 度の描きの前に、手元の Chrome で測った数）。軸・字・枠は今までどおり Painter。依存に `bytemuck`（画面の wasm の時だけ）。wasm は 7.9 MB（gzip 後 2.4 MB）。
- **選び**: 押して選ぶのは、押した所に点が在る時だけ。点の無い所の押しと 2 度押しでは、選びを外さない（外すのは Esc）。
- **依存**: 生成した castlist の client の、使っていない TLS の features を外した（古い `rustls` が `Cargo.lock` から消え、GitHub の弱点の知らせも閉じた。build の中身は変わらない）。
- **呼ぶ先の要る版**: 変わらない（castlist は 2.1.0 から）。
- **動かし方**: 変わらない（image を `ghcr.io/uraitakahito/usagescope:v0.2.0` にして起こし直す。設定・口・data は 0.1.0 と同じ。data が無いので、写しも移行も要らない）。

## 0.1.0

初めの版。AI の使用量（トークンと額）を、見る人が選んだ 4 つの欄（X 軸・Y 軸・色・大きさ）の 2D の散布図で見る画面と、それを配るサーバー。画面は Rust と egui（WebAssembly）で作り、データは、聞かれるたびに castlist の使用量の行（`ListUsage`）を読んで、小さな形で中継する。data は持たない（DB も volume も無い）。3D・時の窓・表は、まだ無い。

- **サーバーの骨**: binary `usagescope-server`。設定は環境変数 `USAGESCOPE_LISTEN`（待ち受ける所。既定は `0.0.0.0:8080`）と `USAGESCOPE_CASTLIST_URL`（castlist に聞く先。`http://<host>:<port>` の形。**要る**。無い・形が違うなら、訳を出して起きない）。`GET /healthz`（生きているかと版と今の時刻と、埋め込んだ画面が build した物（`"web": "built"`）か代わりの物（`"placeholder"`）かの JSON）。止める合図（SIGTERM・SIGINT）で、走っている物を終えてから閉じる。
- **守り**: castlist・pagetray・callboard と同じ（`Host` が `127.0.0.1`・`localhost` だけ・`Origin` の付いた書く要求は 403・時間切れ 5 秒（`/api/rows` だけ 20 秒）・本文 2 MiB・`nosniff`・`no-referrer`・画面の応答に CSP）。書く道を持たないので、`GET`・`HEAD` のほかの method は 405。CSP の `script-src` は `'self' 'wasm-unsafe-eval'`（画面を WebAssembly で配るため。JavaScript の `eval` は許さない）。
- **画面**（`GET /`）: Rust と egui（WebAssembly）の画面。直近 31 日（7 日・31 日・90 日・1 年から選べる）の使用量の行を、見る人が選んだ 4 つの欄（X 軸・Y 軸・色・大きさ。初めは 時刻・金額・モデル・出力トークン）の 2D の散布図にする。欄は 13（時刻・モデル・役割・課題・席・手伝いの種類・金額・入力・出力・cache 読み・cache 書きのトークン・回の数・文脈の長さ）。
  - 同じ席・同じ 10 分（UTC）・同じモデル・同じ手伝いの種類の行は、1 つの点にまとめる（数は足し、文脈の長さは大きい方）。金額・トークン・回の数は log の軸。カテゴリは、金額の合計が大きい順。
  - 「読み直す」と、10 分おきの自動の読み直し（画面を描いている間だけ）。答えが途中までなら帯を出す。castlist に届かない時は、前に読めた行を出したまま、帯に訳と最後に読めた時刻を出す。
  - 画面の file（`/app.css`・`/boot.js`・`/favicon.svg`・`/usagescope.js`・`/usagescope_bg.wasm`）は binary に埋め込み、`Cache-Control: no-cache` と `ETag`（合えば 304）を付けて配る。入口の HTML に inline の script・style は無い（CSP は変えていない）。`Accept-Encoding: gzip` の問いには、画面の file と `/api/rows` を gzip で返す。
  - 入口の URL の `#` の引数で、初めの期間と欄の割り当てを渡せる（例 `/#days=7&x=model&y=cost&color=role&size=turns`。`days` は 7・31・90・365、ほかは欄の id。知らない名・値は読み飛ばす）。その画面への link を渡せる。
  - 画面は canvas 1 枚なので、ブラウザのページ内の検索と読み上げは効かない。今の状態は `document.body` の `data-` の欄（`data-state` など）に書く。
- **使用量の行の中継**: `GET /api/rows?from=<RFC 3339>&to=<RFC 3339>`。castlist の `ListUsage` を、聞かれるたびに読んで、小さな形（列ごとの配列の JSON。席・model・役割・課題・手伝いの種類は、名の表への番号）で返す。何も覚えない（控えも cache も持たない）。画面が読む、ただ 1 つの API。
  - 役割はアクターのラベル `tpm.role`、課題は `tpm.subject`（無ければ `tpm.key`）で引く（callboard の使用量の画面と同じ）。
  - 上限: 期間は 366 日まで（超えれば 400）。castlist には 31 日までの窓に分けて、1 頁 1,000 行で聞き、頁は合わせて 100 まで。castlist への 1 回の問いは 3 秒、読む全体は 15 秒。頁の上限か 15 秒の期限で切れた時は、そこまでの行に `truncated: true` と `truncatedBy`（`"pages"`・`"time"`）を付けて 200 で返す。
  - castlist を読むのは 1 度に 1 つ。後の問いは並んで待ち、待ちが 4 つを超えたら 503。並んで待つ内に期限が来て、1 頁も読めなかった時も 503。castlist に聞けない時は 502。
- **まだ無い物**: 3D・時の窓・表。
- **呼ぶ先の要る版**: castlist は 2.1.0 から（`ListUsage`）。それより古い castlist に向けると、usagescope は起きるが、`/api/rows` が 502 になる。
- **動かし方**: image は `ghcr.io/uraitakahito/usagescope:v0.1.0`（arm64。中身は binary `usagescope-server` 1 つで、画面はその中に埋め込んである）。host の `127.0.0.1:8804` に出し、castlist に聞く先を `USAGESCOPE_CASTLIST_URL` で渡す（`container run -d --name usagescope -p 127.0.0.1:8804:8080 -m 200M -c 1 -e USAGESCOPE_CASTLIST_URL=http://castlist.box:8080 ghcr.io/uraitakahito/usagescope:v0.1.0`。本の「動かす」）。data も volume も持たないので、止めても、起こし直しても、失う物は無い。`/healthz` の `web` が `built` なら、画面の入った image。
