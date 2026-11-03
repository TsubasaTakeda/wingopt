//! モデル全体([`Model`])・IR スキーマ版([`SCHEMA_VERSION`])と、小さな表
//! (制約グループの [`GroupTable`]、任意の名前の [`NameTable`]、メタ情報の [`Meta`])。
//!
//! 整合性の検査 `Model::validate` は `validate.rs` にある。関連:`variable.rs`、`linear.rs`、`objective.rs`。

use crate::{GlobalConstraints, GroupId, IntervalTable, IrError, LinearBlock, Objective, VarTable};

/// IR のスキーマ版。型の意味や形が変わったら上げる(手順は skill: change-ir-schema)。
/// 版 2 で列指向(CSR)になった(ADR 0009)。版 3 で大域制約・論理制約・区間が入った(ADR 0024)。
pub const SCHEMA_VERSION: u32 = 3;

/// メタ情報。時刻は入れない(同じモデルは同じバイト列になる)。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Meta {
    /// モデル名(任意)。
    pub name: Option<String>,
    /// モデルを作ったツール(例:`wingopt-modeler 0.0.0`)。
    pub producer: String,
}

/// 制約グループの表。添字が `GroupId`。名前は必須で一意。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GroupTable {
    /// グループ名。
    pub name: Vec<String>,
    /// `false` ならソルバーは無視する(検証器は評価する)。
    pub active: Vec<bool>,
}

impl GroupTable {
    /// グループの数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.name.len()
    }

    /// グループが無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.name.is_empty()
    }

    /// 有効なグループを追加する。
    ///
    /// # Errors
    ///
    /// グループの数が `u32` を超える場合。
    pub fn push(&mut self, name: impl Into<String>) -> Result<GroupId, IrError> {
        let id = GroupId::from_index(self.len()).ok_or(IrError::TooMany {
            what: "制約グループ",
        })?;
        self.name.push(name.into());
        self.active.push(true);
        Ok(id)
    }

    /// 名前でグループを探す。
    #[must_use]
    pub fn find(&self, name: &str) -> Option<GroupId> {
        let index = self.name.iter().position(|n| n == name)?;
        GroupId::from_index(index)
    }
}

/// 変数名と制約名の表(任意)。各列は空(名前なし)か、対応する表と同じ長さ。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NameTable {
    /// 変数名。
    pub var: Vec<String>,
    /// 線形制約名。
    pub linear: Vec<String>,
}

/// 最適化モデル。モデラーが作り、ソルバーと検証器が読む。
///
/// ```
/// use wingopt_ir::Model;
/// assert!(Model::default().validate().is_ok());
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Model {
    /// このモデルが従う IR スキーマ版。
    pub schema_version: u32,
    /// メタ情報。
    pub meta: Meta,
    /// 変数。
    pub vars: VarTable,
    /// 制約グループ。
    pub groups: GroupTable,
    /// 線形制約。
    pub linear: LinearBlock,
    /// 区間(スケジューリングの制約が参照する)。
    pub intervals: IntervalTable,
    /// 線形以外の制約(大域制約・論理制約・スケジューリング)。
    pub global: GlobalConstraints,
    /// 目的関数。
    pub objective: Objective,
    /// 変数名と制約名(任意)。
    pub names: Option<NameTable>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            meta: Meta::default(),
            vars: VarTable::default(),
            groups: GroupTable::default(),
            linear: LinearBlock::default(),
            intervals: IntervalTable::default(),
            global: GlobalConstraints::default(),
            objective: Objective::default(),
            names: None,
        }
    }
}
