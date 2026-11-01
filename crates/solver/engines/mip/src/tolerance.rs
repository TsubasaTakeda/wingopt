//! MIP エンジンの許容誤差。リテラルを散らさず、ここに集める。
//!
//! 関連:`branch.rs`(整数性の判定と枝刈り)。

/// 整数性の許容誤差:`|x − round(x)|` がこれ以下なら整数とみなす(検証器の既定 1e-6 に合わせる)。
pub(crate) const INTEGRALITY: f64 = 1e-6;

/// 枝刈りの許容誤差(相対):緩和の値が `暫定値 − PRUNE · (1 + |暫定値|)` 以上なら、その先に改善は無いとみなす。
pub(crate) const PRUNE: f64 = 1e-9;

/// 丸めた点が上下限と制約を満たすかの許容誤差(相対):`v ≥ l − ε (1 + |l|)` など。
pub(crate) const ROUNDING_FEASIBILITY: f64 = 1e-9;
