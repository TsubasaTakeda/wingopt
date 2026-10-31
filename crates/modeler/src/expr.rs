//! 組み立て用の線形式 [`LinearExpr`](項の列+定数項)。
//!
//! IR には定数項付きの式は無く、`ModelBuilder` が制約では上下限へ、目的項では定数項の列へ移す。
//! 関連:`builder.rs`。

use wingopt_ir::VarId;

/// 線形式 `Σ coef · x[var] + constant`。同じ変数が複数回現れてもよい(組み立て時に足し合わせる)。
///
/// ```
/// use wingopt_ir::VarId;
/// use wingopt_modeler::LinearExpr;
/// let e = LinearExpr::from_terms([(VarId(0), 2.0), (VarId(1), -1.0)], 3.0);
/// assert_eq!(e.terms.len(), 2);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LinearExpr {
    /// `(変数, 係数)` の列。
    pub terms: Vec<(VarId, f64)>,
    /// 定数項。
    pub constant: f64,
}

impl LinearExpr {
    /// 項の列と定数項から作る。
    pub fn from_terms(terms: impl IntoIterator<Item = (VarId, f64)>, constant: f64) -> Self {
        Self {
            terms: terms.into_iter().collect(),
            constant,
        }
    }
}
