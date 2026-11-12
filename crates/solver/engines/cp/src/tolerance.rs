//! CP エンジンの定数(取りうる値の集合の持ち方・無限の上下限の切り方・探索の刻み)。
//!
//! 値の意味と根拠は ADR 0025・0038 と `docs/book/src/techniques/cp/`。関連:`domain.rs`、`compile.rs`、`search.rs`。

/// 値ごとの印(ビット列)を持つ変数の幅の上限。これより広い変数は下限・上限だけで持つ。
pub(crate) const BITSET_WIDTH: u64 = 4096;

/// 無限の上下限を切る値(±10⁹)。これを超える値の解は探さない。
pub(crate) const UNBOUNDED_LIMIT: f64 = 1e9;

/// 実数の係数の線形制約で、丸めの誤差を許す量(相対)。
pub(crate) const LINEAR_SLACK: f64 = 1e-9;

/// 目的の係数が整数でないときの、暫定値から改善を求める量(相対)。
pub(crate) const IMPROVEMENT: f64 = 1e-9;

/// 再出発の失敗の数の単位(Luby 列の 1 にあたる失敗の数と、等比の間隔の最初の失敗の数)。
pub(crate) const RESTART_BASE: u64 = 100;

/// 等比の再出発の間隔の倍率(分子, 分母)。1.5 倍ずつ伸ばす。
pub(crate) const RESTART_GROWTH: (u64, u64) = (3, 2);
/// 暫定解が続けて良くならなかった再出発がこの回数になったら、以後は再出発しない(`cp.restart_stall`)。
pub(crate) const RESTART_STALL_LIMIT: u32 = 8;

/// 停止の合図と時間制限を確かめる間隔(伝播子を呼んだ回数。1 ノードの伝播が重い問題でも時間制限を過ぎすぎない)。
pub(crate) const STOP_CHECK_INTERVAL: u64 = 1024;

/// 大近傍探索で、根で値が決まっていない変数のうち初めに緩める割合。
pub(crate) const LNS_FRACTION: f64 = 0.2;

/// 大近傍探索の、近傍 1 回ごとに緩める割合を増やす・減らす量。
pub(crate) const LNS_FRACTION_STEP: f64 = 0.02;

/// 大近傍探索の、緩める割合の範囲。
pub(crate) const LNS_FRACTION_RANGE: (f64, f64) = (0.02, 0.9);

/// 大近傍探索の、近傍 1 回で許す失敗の数。
pub(crate) const LNS_FAILURES: u64 = 50;

/// 大近傍探索で、近傍で暫定解が良くならなかったときに次の近傍の失敗の数を半分にする回数の上限(最少で区間の 1/16)。
pub(crate) const LNS_MAX_HALVINGS: u32 = 4;
