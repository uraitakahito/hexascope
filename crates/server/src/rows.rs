//! `GET /api/rows?from=<RFC 3339>&to=<RFC 3339>`: castlist の使用量の行（`ListUsage`）の、素の中継。
//!
//! まだ、上限の定数と、castlist を読む順の並びの形だけ（空の実装）。道は、まだ無い。
use std::time::Duration;

use tokio::sync::{Semaphore, SemaphorePermit};
use tokio::time::Instant;

/// この道の path。
pub(crate) const PATH: &str = "/api/rows";

/// 1 頁の行の数。castlist の `ListUsage` が 1 頁に返す上限（既定は 100 なので、必ず付けて聞く。聞く回数を減らすため）。
pub const PAGE_SIZE: i32 = 1000;

/// 1 つの問いで読む頁の上限（窓をまたいで合わせた数）。行は多くて [`PAGE_SIZE`] × これ（10 万行）で、答えを組む memory と、
/// 画面が 1 度に受ける大きさを、ここで抑える。越える分は読まず、切れた印（`truncatedBy: "pages"`）を付ける。
pub const MAX_PAGES: usize = 100;

/// castlist への 1 回の問い（1 頁）を待つ長さ。過ぎれば、castlist が答えないと見て 502。
pub const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(3);

/// castlist を読む全体（並んで待つ時間と、どの頁も合わせて）にかけてよい長さ。この道の自分の時間切れ（[`crate::ROWS_TIMEOUT`]）
/// より短くする（守りの層の時間切れより先に、読めた所までを、切れた印（`truncatedBy: "time"`）を付けて返すため）。
pub const UPSTREAM_BUDGET: Duration = Duration::from_secs(15);

/// 読む順を並んで待てる問いの数。これを超えた問いは、並ばせずに 503 で断る（1 つが長くて 15 秒かかるので、
/// 並びを伸ばすと、後ろの問いは待つだけで期限が来る）。
pub const MAX_WAITING: usize = 4;

/// 1 度に聞ける期間の上限（日）。うるう年の 1 年。越える問いは 400（窓は多くて 12 個）。
pub const MAX_RANGE_DAYS: i64 = 366;

/// 読む順を待つのを、断った訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// 並びが一杯。
    Busy,
    /// 期限までに、順が回ってこなかった。
    Waited,
}

/// castlist を読む順（1 度に 1 つ）と、その並び。
#[derive(Debug)]
struct Queue {
    /// 読んでいる 1 つと、並んで待つ物の席。
    seats: Semaphore,
    /// 読む順（1 つだけ。待つ物は、並んだ順に通る）。
    gate: Semaphore,
}

/// 読む順が来た印。落とすと、次の問いに順が回る。
#[derive(Debug)]
struct Turn<'a> {
    _seat: SemaphorePermit<'a>,
    _gate: SemaphorePermit<'a>,
}

impl Queue {
    /// 読むのは 1 度に 1 つ。`waiting` 個まで並んで待てる。
    fn new(waiting: usize) -> Self {
        Self {
            seats: Semaphore::new(1 + waiting),
            gate: Semaphore::new(1),
        }
    }

    /// 読む順を待つ。並びが一杯なら、待たずに断る。`deadline` までに順が来なければ、断る。
    /// 待っている間に問いが捨てられれば（送り手が切った・時間切れ）、席は空く。
    async fn enter(&self, deadline: Instant) -> Result<Turn<'_>, Refusal> {
        // 空の実装（試験を先に書くための形）。
        let _ = (deadline, &self.seats, &self.gate);
        Err(Refusal::Busy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soon(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    #[tokio::test]
    async fn 読む順は_1_度に_1_つ_期限までに順が来なければ断り_空けば次が通る() {
        let queue = Queue::new(4);
        let far = soon(60_000);
        let first = queue.enter(far).await.unwrap();
        // 読んでいる物が在る間は、期限まで待って断る。
        let started = Instant::now();
        assert_eq!(queue.enter(soon(100)).await.unwrap_err(), Refusal::Waited);
        let took = started.elapsed();
        assert!(
            took >= Duration::from_millis(100) && took < Duration::from_millis(1000),
            "{took:?}"
        );
        // 断られた物は、席も順も残さない: 読んでいた物が退けば、次の物がすぐ通る。
        drop(first);
        let second = queue.enter(soon(100)).await.unwrap();
        drop(second);
    }

    #[tokio::test]
    async fn 並びが一杯なら_待たずに断り_並んだ物は並んだ順に通る() {
        let queue = std::sync::Arc::new(Queue::new(4));
        let far = soon(60_000);
        let first = queue.enter(far).await.unwrap();
        // 4 つが並んで待つ。通った順を残す。
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut waiting = Vec::new();
        for n in 0..4 {
            let (queue, order) = (queue.clone(), order.clone());
            waiting.push(tokio::spawn(async move {
                let turn = queue.enter(far).await.unwrap();
                order.lock().unwrap().push(n);
                tokio::time::sleep(Duration::from_millis(10)).await;
                drop(turn);
            }));
            // 並ぶ順を決める。
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(order.lock().unwrap().is_empty());
        // 5 つ目は、期限が先でも、待たずに断る。
        let started = Instant::now();
        assert_eq!(queue.enter(far).await.unwrap_err(), Refusal::Busy);
        assert!(started.elapsed() < Duration::from_millis(50));
        drop(first);
        for task in waiting {
            task.await.unwrap();
        }
        assert_eq!(*order.lock().unwrap(), [0, 1, 2, 3]);
        // 並びが空けば、また並べる。
        queue.enter(soon(100)).await.unwrap();
    }
}
