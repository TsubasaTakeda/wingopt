//! パラメータの宣言([`ParamSpec`])と値([`ParamValue`])。
//!
//! エンジンは `&'static [ParamSpec]` を定数として持ち、これがパラメータの唯一の情報源になる
//! (ドキュメントのパラメータ一覧も `wingopt params` 経由でここから生成する)。関連:`registry.rs`。

use std::borrow::Cow;
use std::fmt;

/// パラメータの型と許される範囲。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamKind {
    /// 機能の On / Off。
    Feature,
    /// 整数。`min..=max` の範囲。
    Int {
        /// 最小値。
        min: i64,
        /// 最大値。
        max: i64,
    },
    /// 実数。`min..=max` の範囲。
    Float {
        /// 最小値。
        min: f64,
        /// 最大値。
        max: f64,
    },
    /// 選択肢のいずれか。
    Enum {
        /// 選択肢。
        choices: &'static [&'static str],
    },
}

/// パラメータの値。
#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    /// On(`true`)/ Off(`false`)。
    Feature(bool),
    /// 整数。
    Int(i64),
    /// 実数。
    Float(f64),
    /// 選択肢の 1 つ。
    Enum(Cow<'static, str>),
}

/// 安定性。`Planned` は宣言だけで、まだ効果がない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stability {
    /// 計画中(効果はまだない)。
    Planned,
    /// 試験的(挙動や名前が変わりうる)。
    Experimental,
    /// 安定(互換性を保つ)。
    Stable,
}

/// パラメータ 1 つの宣言。
#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    /// ID(`エンジン名.パラメータ名`、例:`lp.presolve`)。
    pub id: &'static str,
    /// 型と範囲。
    pub kind: ParamKind,
    /// 既定値。
    pub default: ParamValue,
    /// 1 行の要約。
    pub summary: &'static str,
    /// 詳しい説明。
    pub doc: &'static str,
    /// 追加された版。
    pub since: &'static str,
    /// 安定性。
    pub stability: Stability,
}

impl ParamValue {
    /// 型の名前(エラーメッセージ用)。
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Feature(_) => "feature",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::Enum(_) => "enum",
        }
    }
}

impl fmt::Display for ParamValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Feature(true) => f.write_str("on"),
            Self::Feature(false) => f.write_str("off"),
            Self::Int(v) => write!(f, "{v}"),
            Self::Float(v) => write!(f, "{v}"),
            Self::Enum(v) => f.write_str(v),
        }
    }
}

impl ParamKind {
    /// 型の名前(`feature` / `int` / `float` / `enum`)。
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Feature => "feature",
            Self::Int { .. } => "int",
            Self::Float { .. } => "float",
            Self::Enum { .. } => "enum",
        }
    }

    /// 範囲の説明(例:`1..=64`、`on | off`)。
    #[must_use]
    pub fn range_text(&self) -> String {
        match self {
            Self::Feature => "on | off".to_owned(),
            Self::Int { min, max } => format!("{min}..={max}"),
            Self::Float { min, max } => format!("{min}..={max}"),
            Self::Enum { choices } => choices.join(" | "),
        }
    }
}

impl fmt::Display for Stability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Planned => "planned",
            Self::Experimental => "experimental",
            Self::Stable => "stable",
        })
    }
}
