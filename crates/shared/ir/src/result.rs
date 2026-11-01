//! 求解結果の型:解・ステータス・終了理由・レベルごとの結果・違反、と Gap の計算。
//!
//! ソルバーが返し、検証器・CLI・Python バインディングが読む。
//! 関連:`run.rs`(求解中のイベントと実行情報)。

use crate::{ConstraintRef, GroupId, VarId};

/// 解。`values[i]` が `VarId(i)` の値。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Solution {
    /// 変数の値(`VarId` の添字順)。
    pub values: Vec<f64>,
}

/// 求解の結論。「何が分かったか」を表す。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum Status {
    /// 最適解が見つかり、最適性が証明された。
    Optimal,
    /// 最適解に達したが、解が上下限か制約を丸め誤差程度(相対 1e-6 以内)破る。違反の量は理由に書く。
    OptimalInexact,
    /// 実行可能解は見つかったが、最適性は証明されていない。
    Feasible,
    /// 実行不能であることが証明された。
    Infeasible,
    /// 非有界であることが証明された。
    Unbounded,
    /// 実行不能か非有界のどちらかであることが分かった。
    InfeasibleOrUnbounded,
    /// 終了までに実行可能解が見つからなかった(実行不能の証明もない)。
    NotFound,
    /// エラーで求解できなかった。
    Error,
}

/// 終了理由。「なぜ止まったか」を表す。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum Termination {
    /// アルゴリズムが結論に達して終了した。
    Completed,
    /// 時間制限に達した。
    TimeLimit,
    /// `StopToken` などで中断された。
    Interrupted,
    /// 指定した数の解が見つかった。
    SolutionLimit,
    /// 反復回数の上限に達した(収束しなかった)。
    IterationLimit,
    /// エラーで停止した。理由は `SolveOutcome::reason` にある。
    Failed,
}

/// 辞書式目的の 1 レベルの結果。分からない値は `None`。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LevelResult {
    /// 暫定解での目的値。
    pub value: Option<f64>,
    /// 証明済みの限界(最小化なら下界、最大化なら上界)。
    pub bound: Option<f64>,
}

impl LevelResult {
    /// このレベルの Gap。計算式は [`gap`] を参照。
    #[must_use]
    pub fn gap(&self) -> Option<f64> {
        gap(self.value?, self.bound?)
    }
}

/// Gap(暫定解の目的値と限界の相対差)を計算する。
///
/// `gap = |value − bound| / |value|`。ただし次の場合は特別に扱う。
///
/// - `value == bound` なら `Some(0.0)`(`value = 0` のときも含む)。
/// - `value` か `bound` が有限でない、または `value = 0` で `bound ≠ 0` なら `None`(定義できない)。
///
/// ```
/// use wingopt_ir::gap;
/// assert_eq!(gap(100.0, 90.0), Some(0.1));
/// assert_eq!(gap(0.0, 0.0), Some(0.0));
/// assert_eq!(gap(0.0, -1.0), None);
/// ```
#[must_use]
pub fn gap(value: f64, bound: f64) -> Option<f64> {
    if !value.is_finite() || !bound.is_finite() {
        return None;
    }
    // 有限値どうしの差が厳密に 0 になるのは value と bound が等しいときだけ
    let diff = (value - bound).abs();
    if diff == 0.0 {
        return Some(0.0);
    }
    if value == 0.0 {
        return None;
    }
    Some(diff / value.abs())
}

/// 違反の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "type", rename_all = "snake_case")
)]
pub enum ViolationKind {
    /// 変数の下限違反。
    LowerBound {
        /// 違反した変数。
        var: VarId,
    },
    /// 変数の上限違反。
    UpperBound {
        /// 違反した変数。
        var: VarId,
    },
    /// 整数性の違反。
    Integrality {
        /// 違反した変数。
        var: VarId,
    },
    /// 制約の違反。
    Constraint {
        /// 違反した制約。
        constraint: ConstraintRef,
    },
}

/// 検証器が見つけた違反 1 件。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Violation {
    /// 違反の種類と対象。
    pub kind: ViolationKind,
    /// 対象が属する制約グループ。変数の違反では `None`。
    pub group: Option<GroupId>,
    /// 対象のグループが無効化されていたか(無効グループの違反は解の誤りではない)。
    pub group_active: bool,
    /// 違反量(許容誤差を超えた分ではなく、生の差)。
    pub amount: f64,
}
