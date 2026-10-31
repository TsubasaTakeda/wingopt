//! 検証で使う許容誤差([`Tolerances`])。
//!
//! 値はすべて絶対誤差。関連:`check.rs`。

/// 検証の許容誤差。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerances {
    /// 上下限と制約の違反を許す量(絶対値)。
    pub feasibility: f64,
    /// 整数変数が整数から離れてよい量(絶対値)。
    pub integrality: f64,
}

impl Default for Tolerances {
    fn default() -> Self {
        Self {
            feasibility: 1e-6,
            integrality: 1e-6,
        }
    }
}
