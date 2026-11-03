//! 局所探索エンジンの定数(無限の上下限の切り方・違反とみなす量・候補の値の数・タブーの長さ)。
//!
//! 値の意味と根拠は ADR 0026 と `docs/book/src/techniques/ls/`。関連:`compile.rs`、`search.rs`、`state.rs`。

/// 無限の上下限を切る値(±10⁹)。
pub(crate) const UNBOUNDED_LIMIT: f64 = 1e9;

/// 線形の行の違反量で、これ以下は満たしているとみなす量(相対)。
pub(crate) const LINEAR_SLACK: f64 = 1e-9;

/// 目的の係数が整数でないときの、暫定値から改善を求める量(相対)。
pub(crate) const IMPROVEMENT: f64 = 1e-9;

/// 候補の値を全て試す変数の幅の上限。これより広い変数は、端・±1・±歩幅・乱数の値だけを試す。
pub(crate) const FULL_SCAN_WIDTH: i64 = 64;

/// 広い変数で試す乱数の値の数。
pub(crate) const RANDOM_CANDIDATES: usize = 4;

/// 動かした変数を動かさない反復の数(タブーの長さ)。
pub(crate) const TABU_TENURE: u64 = 10;

/// 停止の合図と時間制限を確かめる間隔(反復の数)。
pub(crate) const STOP_CHECK_INTERVAL: u64 = 256;

/// 1 反復で試す、2 つの変数の値の入れ替えの数の上限。
pub(crate) const SWAP_PAIRS: usize = 32;

/// 表引きで決める変数の、入力の幅(上限 − 下限 + 1)の上限。広い入力の表は作らない(table のまま扱う)。
pub(crate) const LOOKUP_MAX_WIDTH: usize = 4096;

/// 重みを増やしても手を打てない局所最小がこれを超えて続いたら、悪くなる手でも打つ(`ls.weighting`)。
pub(crate) const STUCK_LIMIT: u32 = 10;
