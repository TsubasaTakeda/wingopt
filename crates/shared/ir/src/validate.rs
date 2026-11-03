//! IR の不変条件違反のエラー([`IrError`])と、整合性の検査 `Model::validate`。
//!
//! ファイルから読んだモデルは必ず検査を通す(`wingopt-formats` が呼ぶ)。列の長さ・CSR の形と正規形・
//! ID の参照・数値の有限性・名前の一意性を確かめる。関連:`model.rs`、`linear.rs`。

use std::collections::HashSet;
use std::fmt;

use crate::linear::check_range;
use crate::validate_global::validate_global;
use crate::variable::check_bounds;
use crate::{Model, SCHEMA_VERSION, SparseRows};

/// IR の不変条件違反。
#[derive(Debug, Clone, PartialEq)]
pub enum IrError {
    /// 数値が NaN、または有限であるべき場所で無限大だった。
    NonFinite {
        /// 問題のある値の場所。
        what: String,
    },
    /// 下限が上限を超えている。
    InvalidBounds {
        /// 問題のある要素。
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
    /// 列の長さや CSR の形が合わない、または行が正規形でない。
    Malformed {
        /// 問題のある表と理由。
        what: String,
    },
    /// 名前が重複している。
    DuplicateName {
        /// 要素の種類。
        what: &'static str,
        /// 重複した名前。
        name: String,
    },
    /// 辞書式目的のレベルに目的項が 1 つもない。
    EmptyLevel {
        /// レベルの添字(0 が最優先)。
        level: usize,
    },
    /// 要素の数が ID の範囲(`u32`)を超えた。
    TooMany {
        /// 要素の種類。
        what: &'static str,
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
            Self::Malformed { what } => write!(f, "{what}"),
            Self::DuplicateName { what, name } => {
                write!(f, "{what} の名前 {name} が重複しています")
            }
            Self::EmptyLevel { level } => write!(f, "レベル {level} に目的項がありません"),
            Self::TooMany { what } => write!(f, "{what} の数が上限を超えました"),
            Self::UnsupportedSchema { found } => write!(
                f,
                "IR スキーマ版 {found} には対応していません(対応版: {SCHEMA_VERSION})"
            ),
        }
    }
}

impl std::error::Error for IrError {}

impl Model {
    /// スキーマ版・列の長さ・CSR の形と正規形・ID の参照・数値・名前の一意性を検査する。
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
        let n_vars = self.vars.len();
        let v = &self.vars;
        same_len("変数の表", &[v.kind.len(), v.lb.len(), v.ub.len()])?;
        for i in 0..n_vars {
            check_bounds(v.kind[i], v.lb[i], v.ub[i], || format!("変数 {i}"))?;
        }

        let g = &self.groups;
        same_len("制約グループの表", &[g.name.len(), g.active.len()])?;
        unique("制約グループ", &g.name)?;

        let lin = &self.linear;
        check_rows("線形制約", &lin.rows, n_vars)?;
        let rows = lin.len();
        same_len(
            "線形制約の表",
            &[rows, lin.lower.len(), lin.upper.len(), lin.group.len()],
        )?;
        for i in 0..rows {
            check_range(lin.lower[i], lin.upper[i], || format!("線形制約 {i}"))?;
            check_index(
                || format!("線形制約 {i} のグループ"),
                lin.group[i].0,
                g.len(),
            )?;
        }

        let terms = &self.objective.terms;
        check_rows("目的項", &terms.rows, n_vars)?;
        same_len(
            "目的項の表",
            &[terms.len(), terms.rows.len(), terms.constant.len()],
        )?;
        unique("目的項", &terms.name)?;
        if terms.constant.iter().any(|c| !c.is_finite()) {
            return Err(IrError::NonFinite {
                what: "目的項の定数項".to_owned(),
            });
        }
        for (level, l) in self.objective.levels.iter().enumerate() {
            if l.weights.is_empty() {
                return Err(IrError::EmptyLevel { level });
            }
            for &(term, weight) in &l.weights {
                check_index(|| format!("レベル {level}"), term.0, terms.len())?;
                if !weight.is_finite() {
                    return Err(IrError::NonFinite {
                        what: format!("レベル {level} の重み"),
                    });
                }
            }
        }

        validate_global(self)?;

        if let Some(names) = &self.names {
            optional_len("変数名", names.var.len(), n_vars)?;
            optional_len("線形制約名", names.linear.len(), rows)?;
        }
        Ok(())
    }
}

/// CSR の形(先頭 0・単調増加・末尾が項の数)と、各行の正規形・参照・係数を検査する。
pub(crate) fn check_rows(what: &str, rows: &SparseRows, n_vars: usize) -> Result<(), IrError> {
    let malformed = |reason: &str| IrError::Malformed {
        what: format!("{what}の CSR が不正です({reason})"),
    };
    if rows.start.first() != Some(&0) || rows.start.last() != Some(&rows.var.len()) {
        return Err(malformed("開始位置の先頭か末尾"));
    }
    if rows.var.len() != rows.coef.len() {
        return Err(malformed("変数と係数の長さ"));
    }
    if rows.start.windows(2).any(|w| w[0] > w[1]) {
        return Err(malformed("開始位置が減少している"));
    }
    for i in 0..rows.len() {
        let (vars, coefs) = rows.row(i);
        if vars.windows(2).any(|w| w[0] >= w[1]) {
            return Err(malformed("行の変数が狭義単調増加でない"));
        }
        if let Some(&last) = vars.last() {
            check_index(|| format!("{what} {i}"), last.0, n_vars)?;
        }
        if coefs.iter().any(|&c| !c.is_finite() || c == 0.0) {
            return Err(malformed("係数が 0 か有限でない"));
        }
    }
    Ok(())
}

pub(crate) fn same_len(what: &str, lens: &[usize]) -> Result<(), IrError> {
    if lens.windows(2).all(|w| w[0] == w[1]) {
        Ok(())
    } else {
        Err(IrError::Malformed {
            what: format!("{what}の列の長さが揃っていません: {lens:?}"),
        })
    }
}

fn optional_len(what: &str, len: usize, expected: usize) -> Result<(), IrError> {
    if len == 0 || len == expected {
        Ok(())
    } else {
        Err(IrError::Malformed {
            what: format!("{what}の数 {len} が {expected} と一致しません(名前なしなら空にする)"),
        })
    }
}

fn unique(what: &'static str, names: &[String]) -> Result<(), IrError> {
    let mut seen = HashSet::new();
    match names.iter().find(|n| !seen.insert(n.as_str())) {
        Some(name) => Err(IrError::DuplicateName {
            what,
            name: name.clone(),
        }),
        None => Ok(()),
    }
}

pub(crate) fn check_index(
    what: impl FnOnce() -> String,
    index: u32,
    len: usize,
) -> Result<(), IrError> {
    if (index as usize) < len {
        Ok(())
    } else {
        Err(IrError::UnknownId {
            what: what(),
            index,
        })
    }
}
