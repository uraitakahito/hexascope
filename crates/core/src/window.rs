//! 期間を、castlist の `ListUsage` が 1 度に受ける長さまでの窓に分ける。
use time::{Duration, OffsetDateTime};

/// 窓 1 つの長さの上限（日）。castlist の `ListUsage` は、`to - from` が 31 日を越える問いを断る。
pub const WINDOW_DAYS: i64 = 31;

/// 期間 `[from, to)` を、[`WINDOW_DAYS`] 日までの窓 `[始め, 終わり)` に、前から順に分ける。
/// - 隣り合う窓は境で重ならない（前の窓の終わりが、次の窓の始め。castlist は始めを含み、終わりを含まない）。
/// - 最後の窓は短くてよい。
/// - `from >= to` は窓 0 個。
pub fn windows(from: OffsetDateTime, to: OffsetDateTime) -> Vec<(OffsetDateTime, OffsetDateTime)> {
    // 空の実装（試験を先に書くための形）。
    let _ = (from, to, Duration::days(WINDOW_DAYS));
    Vec::new()
}
