//! [`ModelBuilder`]:変数・制約・目的項・辞書式レベルを登録して IR を作る。
//!
//! 名前の重複や未登録の目的項名は [`ModelBuilder::build`] でまとめて検査する。
//! 関連:`error.rs`、`wingopt_ir::Model`。

use std::collections::{HashMap, HashSet};

use wingopt_ir::{
    Constraint, ConstraintGroup, ConstraintId, GroupId, LinearConstraint, LinearExpr, Model,
    ObjectiveLevel, ObjectiveTerm, Sense, TermId, VarId, VarKind, Variable,
};

use crate::BuildError;

/// IR モデルの組み立て役。
#[derive(Debug, Default)]
pub struct ModelBuilder {
    model: Model,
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
        let id = next_id(self.model.variables.len(), VarId::from_index, "変数")?;
        self.model
            .variables
            .push(Variable::new(name, kind, lb, ub)?);
        Ok(id)
    }

    /// 有効な制約グループを追加する。
    ///
    /// # Errors
    ///
    /// グループの数が上限を超えた場合。
    pub fn add_group(&mut self, name: impl Into<String>) -> Result<GroupId, BuildError> {
        let id = next_id(self.model.groups.len(), GroupId::from_index, "制約グループ")?;
        self.model.groups.push(ConstraintGroup {
            name: name.into(),
            active: true,
        });
        Ok(id)
    }

    /// 名前で指定した制約グループの有効・無効を切り替える。
    ///
    /// # Errors
    ///
    /// その名前のグループが無い場合。
    pub fn set_group_active(&mut self, name: &str, active: bool) -> Result<(), BuildError> {
        let group = (self.model.groups.iter_mut().find(|g| g.name == name)).ok_or_else(|| {
            BuildError::UnknownName {
                what: "制約グループ",
                name: name.to_owned(),
            }
        })?;
        group.active = active;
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
        expr: LinearExpr,
        lower: f64,
        upper: f64,
    ) -> Result<ConstraintId, BuildError> {
        let id = next_id(
            self.model.constraints.len(),
            ConstraintId::from_index,
            "制約",
        )?;
        let c = LinearConstraint::new(group, expr, lower, upper)?;
        self.model.constraints.push(Constraint::Linear(c));
        Ok(id)
    }

    /// 目的項を登録する。
    ///
    /// # Errors
    ///
    /// 目的項の数が上限を超えた場合。
    pub fn add_term(
        &mut self,
        name: impl Into<String>,
        expr: LinearExpr,
    ) -> Result<TermId, BuildError> {
        let id = next_id(
            self.model.objective.terms.len(),
            TermId::from_index,
            "目的項",
        )?;
        self.model.objective.terms.push(ObjectiveTerm {
            name: name.into(),
            expr,
        });
        Ok(id)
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

    /// 名前の整合性と IR の不変条件を検査して、モデルを作る。
    ///
    /// # Errors
    ///
    /// 名前の重複、レベルが参照する目的項名の未登録、空のレベル、IR の不変条件違反の場合。
    pub fn build(mut self) -> Result<Model, BuildError> {
        let vars = self.model.variables.iter().map(Variable::name);
        ensure_unique("変数", vars)?;
        ensure_unique(
            "制約グループ",
            self.model.groups.iter().map(|g| g.name.as_str()),
        )?;
        let terms = self.model.objective.terms.iter().map(|t| t.name.as_str());
        ensure_unique("目的項", terms.clone())?;

        let term_ids: HashMap<&str, TermId> = terms.zip((0..).map(TermId)).collect();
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
        self.model.validate()?;
        Ok(self.model)
    }
}

fn next_id<T>(
    len: usize,
    from_index: fn(usize) -> Option<T>,
    what: &'static str,
) -> Result<T, BuildError> {
    from_index(len).ok_or(BuildError::TooMany { what })
}

fn ensure_unique<'a>(
    what: &'static str,
    names: impl Iterator<Item = &'a str>,
) -> Result<(), BuildError> {
    let mut seen = HashSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(BuildError::DuplicateName {
                what,
                name: name.to_owned(),
            });
        }
    }
    Ok(())
}
