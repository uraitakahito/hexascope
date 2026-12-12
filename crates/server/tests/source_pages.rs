//! 外のデータソースの頁を辿る: 答えに `next`（頁の印）があれば、hexascope が同じ問いに `next` を付けて続きを聞き、列ごとに継いで
//! 1 つの frame で返す。偽のデータソース（頁の印ごとに決まった答えを返す server）を process の中に立てて見る。
//! 頁が 1 つの答え（`next` の無い答え）の中継は `sources.rs` で見る。
mod common;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::routing::get as route;
use common::{Fake, get, json, refused, send};
use hexascope::Config;
use hexascope::config::Settings;
use hexascope_core::frame::{Column, Frame};
use serde_json::Value;
use tower::ServiceExt;

/// 偽のデータソースの道。
const PATH: &str = "/frames/ci";

/// 偽のデータソースの名。
const NAME: &str = "ci-runs";

const DAY: (&str, &str) = ("2026-12-01T00:00:00Z", "2026-12-08T00:00:00Z");

/// 列の記述（どの頁も同じ）。
const FIELDS: &str = r#"[
    {"name": "time", "type": "datetime", "role": "time"},
    {"name": "repo", "type": "string", "role": "dimension"},
    {"name": "minutes", "type": "number", "role": "measure", "unit": "min", "log": true}
  ]"#;

/// 頁 1 つの本文。`values` は 3 つの列（時刻・repo・分）の中身の字、`rest` は足す欄（`"next": "p2",` など。無ければ空）。
fn page(values: [&str; 3], rest: &str) -> String {
    page_of(FIELDS, values, rest)
}

fn page_of(fields: &str, values: [&str; 3], rest: &str) -> String {
    let [time, repo, minutes] = values;
    format!(
        r#"{{
  "protocol": "hexascope/1",
  "source": {{"name": "ci-runs", "title": {{"ja": "CI の回", "en": "CI runs"}}}},
  "from": "2026-12-01T00:00:00.000Z",
  "to": "2026-12-08T00:00:00.000Z",
  {rest}
  "fields": {fields},
  "values": [
    [{time}],
    [{repo}],
    [{minutes}]
  ]
}}"#
    )
}

/// 2 行の頁（`n` 枚目。時刻は 12 月 `n` 日の 9 時と 10 時）。
fn two_rows(n: u32, rest: &str) -> String {
    page(
        [
            &format!(r#""2026-12-0{n}T09:00:00.000Z", "2026-12-0{n}T10:00:00.000Z""#),
            &format!(r#""repo-{n}a", "repo-{n}b""#),
            &format!("{n}.50, {n}.0"),
        ],
        rest,
    )
}

/// 偽のデータソースが、頁の印 1 つに返す答え。
#[derive(Clone)]
struct Reply {
    status: StatusCode,
    body: String,
    /// 答える前に待つ長さ。
    delay: Duration,
}

fn ok(body: String) -> Reply {
    Reply {
        status: StatusCode::OK,
        body,
        delay: Duration::ZERO,
    }
}

/// 頁の印（初めの頁は `None`）ごとに決まった答えを返す偽のデータソース。知らない印には 404。
async fn pages(list: Vec<(Option<&'static str>, Reply)>) -> Fake {
    let list: Arc<HashMap<Option<String>, Reply>> = Arc::new(
        list.into_iter()
            .map(|(next, reply)| (next.map(str::to_owned), reply))
            .collect(),
    );
    let routes = Router::new().route(
        PATH,
        route(move |Query(query): Query<HashMap<String, String>>| {
            let reply = list.get(&query.get("next").cloned()).cloned();
            async move {
                match reply {
                    Some(reply) => {
                        tokio::time::sleep(reply.delay).await;
                        json(reply.status, &reply.body)
                    }
                    None => json(StatusCode::NOT_FOUND, "{}"),
                }
            }
        }),
    );
    Fake::start(routes).await
}

/// 3 枚の頁（2 行ずつ。印は `p2`・`p3`）。
async fn three_pages() -> Fake {
    pages(vec![
        (None, ok(two_rows(1, r#""next": "p2","#))),
        (Some("p2"), ok(two_rows(2, r#""next": "p3","#))),
        (Some("p3"), ok(two_rows(3, ""))),
    ])
    .await
}

fn app(fake: &Fake, config: Config) -> Router {
    let sources = format!("{NAME}={}{PATH}", fake.url());
    let settings = Settings::read(|name| match name {
        "HEXASCOPE_CASTLIST_URL" => Some("http://127.0.0.1:9".to_owned()),
        "HEXASCOPE_SOURCES" => Some(sources.clone()),
        _ => None,
    })
    .unwrap();
    hexascope::app_with(&settings, config)
}

/// `/api/frame` に、データソースの名を付けて聞く path。
fn ask() -> String {
    format!("/api/frame?source={NAME}&from={}&to={}", DAY.0, DAY.1)
}

/// 偽のデータソースが受けた `next` の並び（初めの頁は `None`）。
fn asked(fake: &Fake) -> Vec<Option<String>> {
    fake.seen()
        .iter()
        .map(|seen| seen.query().get("next").cloned())
        .collect()
}

/// 答えの本文の `repo` の列（2 つ目の列）の値。
fn repos(body: &str) -> Vec<String> {
    let top: Value = serde_json::from_str(body).unwrap();
    top["values"][1]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

/// 切れた答えを確かめる: 200・読める frame・`truncated: true`・`truncatedBy`・`next`・`repo` の列。
fn assert_cut(
    (status, body): (StatusCode, &str),
    by: &str,
    next: Option<&str>,
    want_repos: &[&str],
) {
    assert_eq!(status, StatusCode::OK, "{body}");
    let frame = Frame::parse(body).unwrap();
    assert!(frame.truncated, "{body}");
    assert_eq!(frame.truncated_by.as_deref(), Some(by), "{body}");
    assert_eq!(frame.next.as_deref(), next, "{body}");
    assert_eq!(repos(body), want_repos, "{body}");
}

#[tokio::test]
async fn 次の頁の印がある答えは_同じ問いに_next_を付けて辿り_列ごとに継いで_1_つの_frame_で返す() {
    let fake = three_pages().await;
    let app = app(&fake, Config::default());
    let path = format!("{}&table=runs", ask());
    // 表の名を書いた問い。頁はどれも、その表の名を返す。
    let fake_with_table = pages(vec![
        (
            None,
            ok(two_rows(
                1,
                r#""table": "runs", "asOf": "2026-12-08T00:00:01.000Z", "next": "p2","#,
            )),
        ),
        (
            Some("p2"),
            ok(two_rows(
                2,
                r#""table": "runs", "asOf": "2026-12-08T00:00:02.000Z", "next": "p3","#,
            )),
        ),
        (Some("p3"), ok(two_rows(3, r#""table": "runs","#))),
    ])
    .await;
    let with_table = self::app(&fake_with_table, Config::default());
    let (status, headers, body) = send(&with_table, get(&path)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers.get(axum::http::header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(
        headers.get(axum::http::header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
    // 継いだ答えは、1 つの frame として読める。行は頁の順で、終わりの頁まで読んだので `next` も切れた印も無い。
    let frame = Frame::parse(&body).unwrap();
    assert_eq!(frame.next, None);
    assert!(!frame.truncated);
    assert_eq!(frame.truncated_by, None);
    assert_eq!(frame.table.as_deref(), Some("runs"));
    assert_eq!(
        repos(&body),
        [
            "repo-1a", "repo-1b", "repo-2a", "repo-2b", "repo-3a", "repo-3b"
        ]
    );
    assert_eq!(
        frame.columns[2],
        Column::Number(vec![
            Some(1.5),
            Some(1.0),
            Some(2.5),
            Some(2.0),
            Some(3.5),
            Some(3.0)
        ])
    );
    // 題・列・答えた時刻は、1 頁目の物。
    assert_eq!(frame.source.title.ja.as_deref(), Some("CI の回"));
    assert_eq!(frame.as_of.as_deref(), Some("2026-12-08T00:00:01.000Z"));
    assert_eq!(frame.fields.len(), 3);
    // 行は解釈しない: 値の字は、データソースが書いたまま（`1.50` を `1.5` に直さない）。
    for text in ["1.50, 1.0", "2.50, 2.0", "3.50, 3.0"] {
        assert!(body.contains(text), "{text}: {body}");
    }

    // 続きは、同じ問い（from・to・table）に、前の頁の `next` を付けて聞く。
    assert_eq!(
        asked(&fake_with_table),
        [None, Some("p2".to_owned()), Some("p3".to_owned())]
    );
    for seen in fake_with_table.seen() {
        let query = seen.query();
        assert_eq!(query["from"], DAY.0);
        assert_eq!(query["to"], DAY.1);
        assert_eq!(query["table"], "runs");
    }

    // 問いに `next` を書けば、その頁から辿る。
    let (status, _, body) = send(&app, get(&format!("{}&next=p2", ask()))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(repos(&body), ["repo-2a", "repo-2b", "repo-3a", "repo-3b"]);
    assert_eq!(asked(&fake), [Some("p2".to_owned()), Some("p3".to_owned())]);
}

#[tokio::test]
async fn 行の無い頁が混じっても_列を継げる() {
    let fake = pages(vec![
        (None, ok(page(["", "", ""], r#""next": "p2","#))),
        (Some("p2"), ok(two_rows(2, r#""next": "p3","#))),
        (Some("p3"), ok(page([" ", "", ""], r#""next": "p4","#))),
        (Some("p4"), ok(two_rows(4, r#""next": "p5","#))),
        (Some("p5"), ok(page(["", "", ""], ""))),
    ])
    .await;
    let (status, _, body) = send(&app(&fake, Config::default()), get(&ask())).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let frame = Frame::parse(&body).unwrap();
    assert!(!frame.truncated);
    assert_eq!(frame.next, None);
    assert_eq!(repos(&body), ["repo-2a", "repo-2b", "repo-4a", "repo-4b"]);
    assert_eq!(asked(&fake).len(), 5);
}

#[tokio::test]
async fn 続きの頁も_1_頁目と同じに確かめ_読めない頁_合わない頁_列の違う頁_聞けない頁は_502() {
    let other_fields = FIELDS.replace(r#""unit": "min""#, r#""unit": "s""#);
    let cases: Vec<(&str, Reply, &str)> = vec![
        (
            "frame として読めない",
            ok("{\"protocol\": \"hexascope/1\"}".to_owned()),
            "errors.source.invalid",
        ),
        (
            "期間が問いと違う",
            ok(two_rows(2, "").replace("2026-12-08T00:00:00.000Z", "2026-12-09T00:00:00.000Z")),
            "errors.source.mismatch",
        ),
        (
            "列の記述が 1 頁目と違う",
            ok(page_of(
                &other_fields,
                [r#""2026-12-02T09:00:00.000Z""#, r#""repo-2a""#, "2.5"],
                "",
            )),
            "errors.source.invalid",
        ),
        (
            "500",
            Reply {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                body: "{}".to_owned(),
                delay: Duration::ZERO,
            },
            "errors.source.upstream",
        ),
        (
            "知らない印（404）",
            Reply {
                status: StatusCode::NOT_FOUND,
                body: "{}".to_owned(),
                delay: Duration::ZERO,
            },
            "errors.source.upstream",
        ),
    ];
    for (name, second, code) in cases {
        let fake = pages(vec![
            (None, ok(two_rows(1, r#""next": "p2","#))),
            (Some("p2"), second),
        ])
        .await;
        let (status, headers, body) = send(&app(&fake, Config::default()), get(&ask())).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{name}: {body}");
        let (_, got) = refused(&headers, &body, "BadGateway");
        assert_eq!(got, code, "{name}: {body}");
        // 読めた 1 頁目の行も返さない（途中までの行を、切れた印の無いまま見せない）。
        assert!(!body.contains("repo-1a"), "{name}: {body}");
        assert_eq!(asked(&fake).len(), 2, "{name}");
    }
}

#[tokio::test]
async fn 行と頁の上限に届いたら_頁の境で止め_そこまでの行を_pages_の印と次の頁の印で返す() {
    // 既定: 行は 10 万、頁は 64。
    assert_eq!(hexascope::SOURCE_MAX_ROWS, 100_000);
    assert_eq!(hexascope::SOURCE_MAX_PAGES, 64);
    assert_eq!(
        Config::default().source_max_rows,
        hexascope::SOURCE_MAX_ROWS
    );
    assert_eq!(
        Config::default().source_max_pages,
        hexascope::SOURCE_MAX_PAGES
    );

    // 行の上限 3: 2 頁（4 行）を読んだ所で届く。切るのは頁の境だけなので、読んだ頁の行はみな返す。
    let fake = three_pages().await;
    let app_rows = app(
        &fake,
        Config {
            source_max_rows: 3,
            ..Config::default()
        },
    );
    let (status, _, body) = send(&app_rows, get(&ask())).await;
    assert_cut(
        (status, &body),
        "pages",
        Some("p3"),
        &["repo-1a", "repo-1b", "repo-2a", "repo-2b"],
    );
    assert_eq!(asked(&fake).len(), 2);

    // 行の数がちょうど上限でも、続きがあれば切れた印を付ける（続きが無ければ付けない）。
    let fake = three_pages().await;
    let app_exact = app(
        &fake,
        Config {
            source_max_rows: 6,
            ..Config::default()
        },
    );
    let (status, _, body) = send(&app_exact, get(&ask())).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let frame = Frame::parse(&body).unwrap();
    assert!(!frame.truncated, "{body}");
    assert_eq!(repos(&body).len(), 6);

    // 頁の上限 1: 1 頁目で止める。1 頁だけでも、切れた印と次の頁の印を付ける。
    let fake = three_pages().await;
    let app_pages = app(
        &fake,
        Config {
            source_max_pages: 1,
            ..Config::default()
        },
    );
    let (status, _, body) = send(&app_pages, get(&ask())).await;
    assert_cut(
        (status, &body),
        "pages",
        Some("p2"),
        &["repo-1a", "repo-1b"],
    );
    assert_eq!(asked(&fake).len(), 1);
}

#[tokio::test]
async fn 継いだ大きさの上限は_次の頁が上限いっぱいでも越えない時だけ読み_越えるなら_size_の印で止める()
 {
    // 既定: 継いだ大きさは 24 MiB（1 頁の上限 4 MiB の 6 枚）。
    assert_eq!(hexascope::SOURCE_MAX_JOINED, 24 * 1024 * 1024);
    assert_eq!(
        Config::default().source_max_joined,
        hexascope::SOURCE_MAX_JOINED
    );

    let one = two_rows(1, r#""next": "p2","#).len();
    // 1 頁の上限は 1,024 byte。2 頁を読んだ後は、もう 1 頁（上限いっぱい）を足すと越えるので、3 頁目を聞かない。
    let fake = three_pages().await;
    let app = app(
        &fake,
        Config {
            source_max_bytes: 1024,
            source_max_joined: one + 1024 + 100,
            ..Config::default()
        },
    );
    let (status, _, body) = send(&app, get(&ask())).await;
    assert_cut(
        (status, &body),
        "size",
        Some("p3"),
        &["repo-1a", "repo-1b", "repo-2a", "repo-2b"],
    );
    assert_eq!(asked(&fake).len(), 2);
}

#[tokio::test]
async fn 続きを読む内に全体の期限が来たら_読めた頁までを_time_の印と次の頁の印で返す() {
    // 2 頁目に 5 秒かかるデータソース。期限は 1 秒。
    let fake = pages(vec![
        (None, ok(two_rows(1, r#""next": "p2","#))),
        (
            Some("p2"),
            Reply {
                delay: Duration::from_secs(5),
                ..ok(two_rows(2, ""))
            },
        ),
    ])
    .await;
    let app = app(
        &fake,
        Config {
            source_budget: Duration::from_secs(1),
            ..Config::default()
        },
    );
    let started = Instant::now();
    let (status, _, body) = send(&app, get(&ask())).await;
    let took = started.elapsed();
    assert_cut((status, &body), "time", Some("p2"), &["repo-1a", "repo-1b"]);
    assert!(
        took >= Duration::from_millis(900) && took < Duration::from_millis(1400),
        "{took:?}"
    );
}

#[tokio::test]
async fn データソースが自分で切った頁で止め_その印と訳をそのまま伝える() {
    let fake = pages(vec![
        (None, ok(two_rows(1, r#""next": "p2","#))),
        (
            Some("p2"),
            ok(two_rows(
                2,
                r#""next": "p3", "truncated": true, "truncatedBy": "quota","#,
            )),
        ),
        (Some("p3"), ok(two_rows(3, ""))),
    ])
    .await;
    let (status, _, body) = send(&app(&fake, Config::default()), get(&ask())).await;
    assert_cut(
        (status, &body),
        "quota",
        Some("p3"),
        &["repo-1a", "repo-1b", "repo-2a", "repo-2b"],
    );
    assert_eq!(asked(&fake).len(), 2);
}

#[tokio::test]
async fn 継いだ答えを流し終えるまで_次の問いは読み始めない() {
    let fake = three_pages().await;
    let router = app(&fake, Config::default());
    // 1 つ目: 答えの頭までを受け、本文は読まずに持つ（遅い送り先の形）。
    let first = router.clone().oneshot(get(&ask())).await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(asked(&fake).len(), 3);

    // 2 つ目は、1 つ目の本文が残っている間は、並んで待つ（継いだ答えを、同時に 2 つの問いの分は持たない）。
    let second = tokio::spawn({
        let router = router.clone();
        async move { send(&router, get(&ask())).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        asked(&fake).len(),
        3,
        "1 つ目の本文を流し終える前に、2 つ目が読み始めた"
    );

    // 1 つ目の本文を読み終える（か、送り先が切る）と、2 つ目に順が回る。
    drop(first);
    let (status, _, body) = second.await.unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(repos(&body).len(), 6);
    assert_eq!(asked(&fake).len(), 6);
}

#[tokio::test]
async fn 流し終えない送り先の継いだ答えは_限りの長さで切り_次の問いへ順を回す() {
    // 既定: 継いだ答えを流し終えるまでに待つのは 5 秒。
    assert_eq!(hexascope::SOURCE_DRAIN, Duration::from_secs(5));
    assert_eq!(Config::default().source_drain, hexascope::SOURCE_DRAIN);

    let fake = three_pages().await;
    let router = app(
        &fake,
        Config {
            source_drain: Duration::from_millis(300),
            ..Config::default()
        },
    );
    // 1 つ目: 答えの頭までを受け、本文は読まずに持ち続ける（頭だけ読んで止まった送り先の形）。
    let first = router.clone().oneshot(get(&ask())).await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);

    // 2 つ目は、1 つ目が本文を持ったままでも、限りの長さの後に順が回り、終わりまで読める。
    let started = Instant::now();
    let (status, _, body) = send(&router, get(&ask())).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(repos(&body).len(), 6);
    assert!(
        took >= Duration::from_millis(200) && took < Duration::from_millis(1500),
        "{took:?}"
    );

    // 1 つ目の本文は、誤りで終わる（切れた答えを、終わりまで届いた物に見せない）。
    let rest = http_body_util::BodyExt::collect(first.into_body()).await;
    assert!(rest.is_err(), "限りの長さを過ぎた本文が、終わりまで読めた");
}

#[tokio::test]
async fn 続きの頁だけが_hexascope_の知らない型の列を足したら_値をずらして継がず_502() {
    // 2 頁目だけ、頭に知らない型の列がある（列の記述も値の並びも 4 つ）。hexascope は知らない型の列を捨てて読むので、
    // 読んだ後の列は 1 頁目と同じに見える。継ぐのは本文の値の並びの位置なので、そのまま継ぐと値が 1 列ずれる。
    let more_fields = FIELDS.replacen(
        '[',
        r#"[{"name": "later", "type": "duration-v2", "role": "dimension"},"#,
        1,
    );
    let second = page_of(
        &more_fields,
        [
            // 値の並びを 1 つ足す（`[{time}]` の所に、並びを 2 つ書く）。
            r#""x"], ["2026-12-02T09:00:00.000Z""#,
            r#""repo-2a""#,
            "2.5",
        ],
        "",
    );
    assert_eq!(Frame::parse(&second).unwrap().fields.len(), 3);
    let fake = pages(vec![
        (None, ok(two_rows(1, r#""next": "p2","#))),
        (Some("p2"), ok(second)),
    ])
    .await;
    let (status, headers, body) = send(&app(&fake, Config::default()), get(&ask())).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    let (_, code) = refused(&headers, &body, "BadGateway");
    assert_eq!(code, "errors.source.invalid", "{body}");
}

#[tokio::test]
async fn 問いに表の名が無い時も_続きの頁の表が_1_頁目と違えば_502() {
    for (name, second) in [("別の表", r#""table": "jobs","#), ("表の名が無い", "")] {
        let fake = pages(vec![
            (None, ok(two_rows(1, r#""table": "runs", "next": "p2","#))),
            (Some("p2"), ok(two_rows(2, second))),
        ])
        .await;
        let (status, headers, body) = send(&app(&fake, Config::default()), get(&ask())).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{name}: {body}");
        let (_, code) = refused(&headers, &body, "BadGateway");
        assert_eq!(code, "errors.source.mismatch", "{name}: {body}");
        assert!(!body.contains("repo-1a"), "{name}: {body}");
    }
}

#[tokio::test]
async fn 頁が_1_つの答えは_values_を_2_度書いた本文でも_今までどおりそのまま返す() {
    // 同じ欄が 2 度あれば後ろの物を読む（`Frame::parse`）。継がない答えは、列を切り出さず、本文に手を入れない。
    let twice = two_rows(1, r#""values": [],"#);
    assert!(Frame::parse(&twice).is_ok());
    let fake = pages(vec![(None, ok(twice.clone()))]).await;
    let (status, _, body) = send(&app(&fake, Config::default()), get(&ask())).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, twice);
}

#[tokio::test]
async fn 頁が_1_つの答えは_本文を流し終える前に_次の問いへ順を回す() {
    let fake = pages(vec![(None, ok(two_rows(1, "")))]).await;
    let router = app(&fake, Config::default());
    let first = router.clone().oneshot(get(&ask())).await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    // 1 頁（4 MiB まで）の答えは、今までどおり、本文を持たれていても次の問いが読める。
    let (status, _, body) = send(&router, get(&ask())).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(asked(&fake).len(), 2);
    drop(first);
}

/// 頁 1 つに `delay` かかる 3 枚の頁（2 行ずつ）。
async fn slow_pages(delay: Duration) -> Fake {
    let slow = |body| Reply { delay, ..ok(body) };
    pages(vec![
        (None, slow(two_rows(1, r#""next": "p2","#))),
        (Some("p2"), slow(two_rows(2, r#""next": "p3","#))),
        (Some("p3"), slow(two_rows(3, ""))),
    ])
    .await
}

/// 同じ問いを 5 つ同時に聞いた答え（結ぶ見え方が、表ごとの問いを同時に出す形）。
async fn five(app: &Router) -> Vec<(StatusCode, String)> {
    let asks: Vec<_> = (0..5)
        .map(|_| {
            let app = app.clone();
            tokio::spawn(async move { send(&app, get(&ask())).await })
        })
        .collect();
    let mut out = Vec::new();
    for ask in asks {
        let (status, _, body) = ask.await.unwrap();
        out.push((status, body));
    }
    out
}

#[tokio::test]
async fn 頁を辿る問いを_5_つ同時に聞いても_期限の内に順が回れば_どれも終わりまで読める() {
    // 1 つの問いに 0.3 秒（0.1 秒の頁が 3 枚）。5 つを順に読んで 1.5 秒。期限は 15 秒（既定）。
    let fake = slow_pages(Duration::from_millis(100)).await;
    let app = app(&fake, Config::default());
    for (status, body) in five(&app).await {
        assert_eq!(status, StatusCode::OK, "{body}");
        let frame = Frame::parse(&body).unwrap();
        assert!(!frame.truncated, "{body}");
        assert_eq!(repos(&body).len(), 6, "{body}");
    }
    assert_eq!(asked(&fake).len(), 15);
}

#[tokio::test]
async fn 頁を辿る問いを_5_つ同時に聞いて期限に収まらない時_後ろの問いは_読めた頁までか_503_で返る()
{
    // 1 つの問いに 0.6 秒（0.2 秒の頁が 3 枚）。5 つを順に読むと 3 秒で、期限の 1 秒に収まらない。
    let fake = slow_pages(Duration::from_millis(200)).await;
    let app = app(
        &fake,
        Config {
            source_budget: Duration::from_secs(1),
            ..Config::default()
        },
    );
    let (mut whole, mut cut, mut waited) = (0, 0, 0);
    for (status, body) in five(&app).await {
        match status {
            StatusCode::OK => {
                let frame = Frame::parse(&body).unwrap();
                if frame.truncated {
                    // 読めた頁の境で切れ、続きの印を持つ。
                    assert_eq!(frame.truncated_by.as_deref(), Some("time"), "{body}");
                    assert!(frame.next.is_some(), "{body}");
                    assert!(matches!(repos(&body).len(), 2 | 4), "{body}");
                    cut += 1;
                } else {
                    assert_eq!(repos(&body).len(), 6, "{body}");
                    whole += 1;
                }
            }
            // 順が回る前か、順を受け取った間際に期限が来た問い（読めないのは、このデータソースだけ）。前の問いは自分の期限まで
            // 順を握るので、同じころに聞いた後ろの問いは、自分の期限の間際に順を受け取る（並んだ長さの方が長いので 502 でなく 503）。
            StatusCode::SERVICE_UNAVAILABLE => {
                let code: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(code["code"], "errors.source.waited", "{body}");
                waited += 1;
            }
            other => panic!("思わぬ答え {other}: {body}"),
        }
    }
    // 前の問いは終わりまで読め、後ろの問いは切れるか並んだまま期限が来る（途中の頁を落として継ぐことは無い）。
    assert!(whole >= 1, "終わりまで読めた問いが無い");
    assert!(
        cut + waited >= 3,
        "whole {whole}・cut {cut}・waited {waited}"
    );
}

#[tokio::test]
async fn 頁を辿る問いを_20_ms_ずつずらして_5_つ聞いて期限に収まらない時_後ろの問いは_502_でなく_503()
 {
    // ブラウザから届く問いは、同時でも ms ずつずれる。前の問いは自分の期限まで順を握るので、後ろの問いは自分の期限の
    // 20 ms ほど前に順を受け取り、1 頁目（0.2 秒）を読む内に期限が来る。並んだ長さの方が長いので、データソースに聞けない
    // （502）でなく、順が回ってこなかった（503）。
    // 問いの間（20 ms）が 1 頁の遅さ（200 ms）より短いことに頼る（後ろの問いが読める長さは、ほぼ前の問いとの間）。間を広げない。
    let fake = slow_pages(Duration::from_millis(200)).await;
    let app = app(
        &fake,
        Config {
            source_budget: Duration::from_secs(1),
            ..Config::default()
        },
    );
    let mut asks = Vec::new();
    for _ in 0..5 {
        let app = app.clone();
        asks.push(tokio::spawn(async move { send(&app, get(&ask())).await }));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut out = Vec::new();
    for ask in asks {
        let (status, _, body) = ask.await.unwrap();
        out.push((status, body));
    }
    // 1 つ目は終わりまで、2 つ目は読めた頁まで（期限の間際に 2 頁目を読み終えるかで、2 行か 4 行）。
    assert_eq!(out[0].0, StatusCode::OK, "{}", out[0].1);
    assert!(!Frame::parse(&out[0].1).unwrap().truncated, "{}", out[0].1);
    assert_eq!(out[1].0, StatusCode::OK, "{}", out[1].1);
    assert!(Frame::parse(&out[1].1).unwrap().truncated, "{}", out[1].1);
    for (status, body) in &out[2..] {
        assert_eq!(*status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
        let code: Value = serde_json::from_str(body).unwrap();
        assert_eq!(code["code"], "errors.source.waited", "{body}");
    }
}
