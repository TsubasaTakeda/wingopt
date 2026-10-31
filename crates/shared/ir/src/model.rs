//! モデル全体([`Model`])・IR スキーマ版([`SCHEMA_VERSION`])・不変条件違反のエラー([`IrError`])。
//!
//! [`Model::validate`] は参照の整合性と数値の有限性を検査する。ファイルから読んだモデルは
//! 必ずこれを通す(`wingopt-formats` が呼ぶ)。関連:`variable.rs`、`constraint.rs`、`objective.rs`。

use std::fmt;

use crate::{Constraint, ConstraintGroup, Objective, Variable};

/// IR のスキーマ版。型の意味や形が変わったら上げる(手順は skill: change-ir-schema)。
pub const SCHEMA_VERSION: u32 = 1;

/// 最適化モデル。モデラーが作り、ソルバーと検証器が読む。
///
/// ```
/// use wingopt_ir::Model;
/// let model = Model::default();
/// assert!(model.validate().is_ok());
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Model {
    /// このモデルが従う IR スキーマ版。
    pub schema_version: u32,
    /// 変数。添字が `VarId`。
    pub variables: Vec<Variable>,
    /// 制約グループ。添字が `GroupId`。
    pub groups: Vec<ConstraintGroup>,
    /// 制約。添字が `ConstraintId`。
    pub constraints: Vec<Constraint>,
    /// 目的関数。
    pub objective: Objective,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            variables: Vec::new(),
            groups: Vec::new(),
            constraints: Vec::new(),
            objective: Objective::default(),
        }
    }
}

impl Model {
    /// スキーマ版・各要素の不変条件・ID 参照・数値の有限性を検査する。
    ///
    /// # Errors
    ///
    /// 最初に見つかった違反を返す。
    pub fn validate(&self) -> Result<(), IrError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(IrError::UnsupportedSchema {
                found: self.schema_version,
            });
        }
        for var in &self.variables {
            var.validate()?;
        }
        for (i, constraint) in self.constraints.iter().enumerate() {
            let Constraint::Linear(c) = constraint;
            c.validate()?;
            let what = format!("制約 {i}");
            check_index(&what, c.group().0, self.groups.len())?;
            for &(var, _) in &c.expr().terms {
                check_index(&what, var.0, self.variables.len())?;
            }
        }
        for term in &self.objective.terms {
            let what = format!("目的項 {}", term.name);
            for &(var, coef) in &term.expr.terms {
                check_index(&what, var.0, self.variables.len())?;
                check_finite(&what, coef)?;
            }
            check_finite(&what, term.expr.constant)?;
        }
        for (i, level) in self.objective.levels.iter().enumerate() {
            let what = format!("レベル {i}");
            if level.weights.is_empty() {
                return Err(IrError::EmptyLevel { level: i });
            }
            for &(term, weight) in &level.weights {
                check_index(&what, term.0, self.objective.terms.len())?;
                check_finite(&what, weight)?;
            }
        }
        Ok(())
    }
}

fn check_index(what: &str, index: u32, len: usize) -> Result<(), IrError> {
    if (index as usize) < len {
        Ok(())
    } else {
        Err(IrError::UnknownId {
            what: what.to_owned(),
            index,
        })
    }
}

fn check_finite(what: &str, value: f64) -> Result<(), IrError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(IrError::NonFinite {
            what: what.to_owned(),
        })
    }
}

/// IR の不変条件違反。
#[derive(Debug, Clone, PartialEq)]
pub enum IrError {
    /// 数値が NaN、または有限であるべき場所で無限大だった。
    NonFinite {
        /// 問題のある値の場所(例:`variable x の係数`)。
        what: String,
    },
    /// 下限が上限を超えている。
    InvalidBounds {
        /// 問題のある要素の名前。
        what: String,
        /// 下限。
        lower: f64,
        /// 上限。
        upper: f64,
    },
    /// 存在しない ID を参照している。
    UnknownId {
        /// 参照している場所。
        what: String,
        /// 参照された添字。
        index: u32,
    },
    /// 辞書式目的のレベルに目的項が 1 つもない。
    EmptyLevel {
        /// レベルの添字(0 が最優先)。
        level: usize,
    },
    /// スキーマ版が対応外。
    UnsupportedSchema {
        /// ファイル等に記録されていた版。
        found: u32,
    },
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { what } => write!(f, "{what} が有限の数ではありません"),
            Self::InvalidBounds { what, lower, upper } => {
                write!(f, "{what} の下限 {lower} が上限 {upper} を超えています")
            }
            Self::UnknownId { what, index } => {
                write!(f, "{what} が存在しない ID {index} を参照しています")
            }
            Self::EmptyLevel { level } => write!(f, "レベル {level} に目的項がありません"),
            Self::UnsupportedSchema { found } => write!(
                f,
                "IR スキーマ版 {found} には対応していません(対応版: {})",
                crate::SCHEMA_VERSION
            ),
        }
    }
}

impl std::error::Error for IrError {}
