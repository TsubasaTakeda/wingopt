//! [`ModelBuilder`]:変数・制約・目的項・辞書式レベルを登録して列指向の IR を作る。
//!
//! 行は IR の表に追加する時点で正規形になる。変数名の重複と、レベルが参照する目的項名は
//! [`ModelBuilder::build`] でまとめて検査する。関連:`expr.rs`、`error.rs`、`wingopt_ir::Model`。

use std::collections::{HashMap, HashSet};

use wingopt_ir::{
    ConstraintRef, GroupId, Model, NameTable, ObjectiveLevel, Sense, TermId, VarId, VarKind,
};

use crate::{BuildError, LinearExpr};

/// IR モデルの組み立て役。
#[derive(Debug, Default)]
pub struct ModelBuilder {
    pub(crate) model: Model,
    /// 変数名(`build` で `NameTable` に入れる)。
    pub(crate) var_names: Vec<String>,
    /// 名前で指定された辞書式レベル。`build` で `TermId` に解決する。
    levels: Vec<Vec<(String, f64)>>,
}

impl ModelBuilder {
    /// 空のモデルから始める。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 変数を追加する。
    ///
    /// # Errors
    ///
    /// 上下限が不正な場合、または変数の数が上限を超えた場合。
    pub fn add_var(
        &mut self,
        name: impl Into<String>,
        kind: VarKind,
        lb: f64,
        ub: f64,
    ) -> Result<VarId, BuildError> {
        let id = self.model.vars.push(kind, lb, ub)?;
        self.var_names.push(name.into());
        Ok(id)
    }

    /// 有効な制約グループを追加する。
    ///
    /// # Errors
    ///
    /// グループの数が上限を超えた場合。
    pub fn add_group(&mut self, name: impl Into<String>) -> Result<GroupId, BuildError> {
        Ok(self.model.groups.push(name)?)
    }

    /// 名前で指定した制約グループの有効・無効を切り替える。
    ///
    /// # Errors
    ///
    /// その名前のグループが無い場合。
    pub fn set_group_active(&mut self, name: &str, active: bool) -> Result<(), BuildError> {
        let group = self
            .model
            .groups
            .find(name)
            .ok_or_else(|| BuildError::UnknownName {
                what: "制約グループ",
                name: name.to_owned(),
            })?;
        self.model.groups.active[group.index()] = active;
        Ok(())
    }

    /// グループ `group` に線形の範囲制約 `lower <= expr <= upper` を追加する。
    ///
    /// # Errors
    ///
    /// 上下限や係数が不正な場合、または制約の数が上限を超えた場合。
    pub fn add_linear(
        &mut self,
        group: GroupId,
        expr: &LinearExpr,
        lower: f64,
        upper: f64,
    ) -> Result<ConstraintRef, BuildError> {
        let terms = expr.terms.iter().copied();
        let index = (self.model.linear).push(group, terms, expr.constant, lower, upper)?;
        Ok(ConstraintRef::linear(index))
    }

    /// 目的項を登録する。
    ///
    /// # Errors
    ///
    /// 係数が有限でない場合、または目的項の数が上限を超えた場合。
    pub fn add_term(
        &mut self,
        name: impl Into<String>,
        expr: &LinearExpr,
    ) -> Result<TermId, BuildError> {
        let terms = expr.terms.iter().copied();
        Ok(self
            .model
            .objective
            .terms
            .push(name, terms, expr.constant)?)
    }

    /// 辞書式レベルを末尾(優先度が最も低い位置)に追加する。重みは目的項名で指定する。
    pub fn add_level<S: Into<String>>(&mut self, weights: impl IntoIterator<Item = (S, f64)>) {
        let level = weights.into_iter().map(|(n, w)| (n.into(), w));
        self.levels.push(level.collect());
    }

    /// 最適化の向きを設定する(既定は最小化)。
    pub fn set_sense(&mut self, sense: Sense) {
        self.model.objective.sense = sense;
    }

    /// モデル名を設定する。
    pub fn set_model_name(&mut self, name: impl Into<String>) {
        self.model.meta.name = Some(name.into());
    }

    /// 名前の整合性と IR の不変条件を検査して、モデルを作る。
    ///
    /// # Errors
    ///
    /// 変数名・グループ名・目的項名の重複、レベルが参照する目的項名の未登録、空のレベル、
    /// IR の不変条件違反の場合。
    pub fn build(mut self) -> Result<Model, BuildError> {
        ensure_unique_var_names(&self.var_names)?;
        let names = &self.model.objective.terms.name;
        let term_ids: HashMap<&str, TermId> = names
            .iter()
            .map(String::as_str)
            .zip((0..).map(TermId))
            .collect();
        let mut levels = Vec::with_capacity(self.levels.len());
        for (index, level) in self.levels.iter().enumerate() {
            if level.is_empty() {
                return Err(BuildError::EmptyLevel { level: index });
            }
            let weights = level
                .iter()
                .map(|(name, w)| match term_ids.get(name.as_str()) {
                    Some(&id) => Ok((id, *w)),
                    None => Err(BuildError::UnknownName {
                        what: "目的項",
                        name: name.clone(),
                    }),
                });
            levels.push(ObjectiveLevel {
                weights: weights.collect::<Result<_, _>>()?,
            });
        }
        self.model.objective.levels = levels;
        concat!("wingopt-modeler ", env!("CARGO_PKG_VERSION"))
            .clone_into(&mut self.model.meta.producer);
        if self.var_names.iter().any(|n| !n.is_empty()) {
            self.model.names = Some(NameTable {
                var: self.var_names,
                linear: Vec::new(),
            });
        }
        self.model.validate()?;
        Ok(self.model)
    }
}

/// 空でない変数名が重複していないかを検査する(名前の無い変数は何個あってもよい)。
fn ensure_unique_var_names(names: &[String]) -> Result<(), BuildError> {
    let mut seen = HashSet::new();
    for name in names.iter().filter(|n| !n.is_empty()) {
        if !seen.insert(name.as_str()) {
            return Err(BuildError::DuplicateName {
                what: "変数",
                name: name.clone(),
            });
        }
    }
    Ok(())
}
