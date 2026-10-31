//! 検証結果([`VerificationReport`])。
//!
//! 違反の一覧と検証にかかった時間を持つ。関連:`check.rs`、`wingopt_ir::Violation`。

use wingopt_ir::Violation;

/// 1 つの解の検証結果。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VerificationReport {
    /// 見つかった違反。無効グループの違反も含む(`Violation::group_active` で区別する)。
    pub violations: Vec<Violation>,
    /// 検証にかかった秒数。
    pub elapsed_secs: f64,
}

impl VerificationReport {
    /// 有効な要素(変数と有効グループの制約)に違反がなければ `true`。
    #[must_use]
    pub fn is_feasible(&self) -> bool {
        self.violations.iter().all(|v| !v.group_active)
    }
}
