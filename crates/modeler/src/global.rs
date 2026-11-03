//! [`ModelBuilder`] の、線形以外の制約(大域制約・論理制約・スケジューリング)を足すメソッド。
//!
//! 引数の式が 1 つの整数の変数でなければ、補助の整数変数を作って線形の等式で結ぶ(ADR 0024 の書き換え)。
//! 定数の配列の element は table に直す。関連:`builder.rs`(本体)、`wingopt_ir::GlobalConstraints`。

use std::collections::BTreeMap;

use wingopt_ir::{ConstraintKind, ConstraintRef, GroupId, IntervalId, Literal, VarId, VarKind};

use crate::{BuildError, LinearExpr, ModelBuilder};

/// リテラルの引数:0-1 変数を表す式と、否定するか。
pub type LiteralArg<'a> = (&'a LinearExpr, bool);

impl ModelBuilder {
    /// `exprs` の値が全て異なる(`all_different`)。
    ///
    /// # Errors
    ///
    /// 式が整数の変数だけでできていない場合、または表の要素数が上限を超えた場合。
    pub fn add_all_different(
        &mut self,
        group: GroupId,
        exprs: &[LinearExpr],
    ) -> Result<ConstraintRef, BuildError> {
        let vars = self.vars_of(group, exprs)?;
        let index = self.model.global.all_different.push(group, vars)?;
        Ok(ConstraintRef::new(ConstraintKind::AllDifferent, index))
    }

    /// `array[index]`(添字は 0 始まり)を値に取る補助の変数を作り、返す(element)。
    ///
    /// # Errors
    ///
    /// 式が整数の変数だけでできていない、配列が空、または要素数が上限を超えた場合。
    pub fn add_element(
        &mut self,
        group: GroupId,
        index: &LinearExpr,
        array: &[LinearExpr],
    ) -> Result<VarId, BuildError> {
        let index = self.var_of(group, index)?;
        let array = self.vars_of(group, array)?;
        let (lo, hi) = array
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                let i = v.index();
                (lo.min(self.model.vars.lb[i]), hi.max(self.model.vars.ub[i]))
            });
        if array.is_empty() {
            return Err(invalid("element の配列が空です"));
        }
        let result = self.aux_var(lo, hi)?;
        self.model
            .global
            .element
            .push(group, index, array, result)?;
        Ok(result)
    }

    /// 定数の配列 `values[index]` を値に取る補助の変数を作り、返す(table に直す)。
    ///
    /// # Errors
    ///
    /// 添字の式が整数の変数だけでできていない、配列が空、値が整数でない、または要素数が上限を超えた場合。
    pub fn add_element_constants(
        &mut self,
        group: GroupId,
        index: &LinearExpr,
        values: impl IntoIterator<Item = f64>,
    ) -> Result<VarId, BuildError> {
        let values: Vec<f64> = values.into_iter().collect();
        let index = self.var_of(group, index)?;
        let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if values.is_empty() {
            return Err(invalid("element の配列が空です"));
        }
        let result = self.aux_var(lo, hi)?;
        let tuples = (0u32..).zip(values).map(|(k, v)| [f64::from(k), v]);
        self.model
            .global
            .table
            .push(group, [index, result], tuples)?;
        Ok(result)
    }

    /// `exprs` の値の組が `tuples` のどれかに一致する(table)。
    ///
    /// # Errors
    ///
    /// 式が整数の変数だけでできていない、組の長さが違う、値が整数でない、または要素数が上限を超えた場合。
    pub fn add_table<T: AsRef<[f64]>>(
        &mut self,
        group: GroupId,
        exprs: &[LinearExpr],
        tuples: impl IntoIterator<Item = T>,
    ) -> Result<ConstraintRef, BuildError> {
        let vars = self.vars_of(group, exprs)?;
        let index = self.model.global.table.push(group, vars, tuples)?;
        Ok(ConstraintRef::new(ConstraintKind::Table, index))
    }

    /// リテラルのどれか 1 つ以上が真(節)。
    ///
    /// # Errors
    ///
    /// リテラルが 0-1 変数でない場合、または要素数が上限を超えた場合。
    pub fn add_clause(
        &mut self,
        group: GroupId,
        literals: &[LiteralArg<'_>],
    ) -> Result<ConstraintRef, BuildError> {
        let literals: Vec<Literal> = literals
            .iter()
            .map(|&l| self.literal_of(l))
            .collect::<Result<_, _>>()?;
        let index = self.model.global.clause.push(group, literals)?;
        Ok(ConstraintRef::new(ConstraintKind::Clause, index))
    }

    /// 「`literal` が真なら `lower <= expr <= upper`」(指示制約)。
    ///
    /// # Errors
    ///
    /// リテラルが 0-1 変数でない、上下限や係数が不正、または要素数が上限を超えた場合。
    pub fn add_indicator(
        &mut self,
        group: GroupId,
        literal: LiteralArg<'_>,
        expr: &LinearExpr,
        lower: f64,
        upper: f64,
    ) -> Result<ConstraintRef, BuildError> {
        let literal = self.literal_of(literal)?;
        let terms = expr.terms.iter().copied();
        let ind = &mut self.model.global.indicator;
        let index = ind.push(group, literal, terms, expr.constant, lower, upper)?;
        Ok(ConstraintRef::new(ConstraintKind::Indicator, index))
    }

    /// 区間 `[start, start + size)` を足す。`presence` が偽なら区間は制約から外れる。
    /// 開始の式が 1 つの変数でなければ、補助の変数をグループ `group` の等式で結ぶ。
    ///
    /// # Errors
    ///
    /// 開始の式が整数の変数だけでできていない、長さが 0 以上の整数でない、リテラルが 0-1 変数でない場合。
    pub fn add_interval(
        &mut self,
        group: GroupId,
        start: &LinearExpr,
        size: f64,
        presence: Option<LiteralArg<'_>>,
    ) -> Result<IntervalId, BuildError> {
        let start = self.var_of(group, start)?;
        let presence = presence.map(|l| self.literal_of(l)).transpose()?;
        Ok(self.model.intervals.push(start, size, presence)?)
    }

    /// 区間どうしが重ならない(`no_overlap`)。
    ///
    /// # Errors
    ///
    /// 要素数が上限を超えた場合(区間の参照は `build` で検査する)。
    pub fn add_no_overlap(
        &mut self,
        group: GroupId,
        intervals: &[IntervalId],
    ) -> Result<ConstraintRef, BuildError> {
        let index = (self.model.global.no_overlap).push(group, intervals.iter().copied())?;
        Ok(ConstraintRef::new(ConstraintKind::NoOverlap, index))
    }

    /// 各時刻で、区間の需要の和が `capacity` 以下(cumulative)。
    ///
    /// # Errors
    ///
    /// 需要か容量が 0 以上の整数でない、または要素数が上限を超えた場合。
    pub fn add_cumulative(
        &mut self,
        group: GroupId,
        tasks: &[(IntervalId, f64)],
        capacity: f64,
    ) -> Result<ConstraintRef, BuildError> {
        let cu = &mut self.model.global.cumulative;
        let index = cu.push(group, tasks.iter().copied(), capacity)?;
        Ok(ConstraintRef::new(ConstraintKind::Cumulative, index))
    }

    fn vars_of(&mut self, group: GroupId, exprs: &[LinearExpr]) -> Result<Vec<VarId>, BuildError> {
        exprs.iter().map(|e| self.var_of(group, e)).collect()
    }

    /// 式を 1 つの整数の変数にする。1 つの変数(係数 1・定数項 0)ならそれ自身、そうでなければ
    /// 補助の整数変数 `y` を作り、グループ `group` に `y − Σ a_j x_j = c` を足す。
    fn var_of(&mut self, group: GroupId, expr: &LinearExpr) -> Result<VarId, BuildError> {
        let mut merged: BTreeMap<VarId, f64> = BTreeMap::new();
        for &(v, a) in &expr.terms {
            *merged.entry(v).or_default() += a;
        }
        merged.retain(|_, a| *a != 0.0);
        let vars = &self.model.vars;
        for &v in merged.keys() {
            if vars.kind.get(v.index()) == Some(&VarKind::Continuous) {
                return Err(invalid("大域制約の式は整数の変数だけで書いてください"));
            }
        }
        let single: Vec<(VarId, f64)> = merged.iter().map(|(&v, &a)| (v, a)).collect();
        if let [(v, a)] = single.as_slice()
            && a.total_cmp(&1.0).is_eq()
            && expr.constant == 0.0
        {
            return Ok(*v);
        }
        let (mut lo, mut hi) = (expr.constant, expr.constant);
        for (&v, &a) in &merged {
            let (l, u) = (a * vars.lb[v.index()], a * vars.ub[v.index()]);
            lo += l.min(u);
            hi += l.max(u);
        }
        let aux = self.aux_var(lo.ceil(), hi.floor())?;
        let mut terms = vec![(aux, 1.0)];
        terms.extend(merged.iter().map(|(&v, &a)| (v, -a)));
        let c = expr.constant;
        self.model.linear.push(group, terms, 0.0, c, c)?;
        Ok(aux)
    }

    /// 名前の無い補助の整数変数。
    fn aux_var(&mut self, lo: f64, hi: f64) -> Result<VarId, BuildError> {
        self.add_var(String::new(), VarKind::Integer, lo, hi)
    }

    /// リテラルの引数を IR のリテラルにする(式は 1 つの 0-1 変数であること)。
    fn literal_of(&self, (expr, negated): LiteralArg<'_>) -> Result<Literal, BuildError> {
        match expr.terms.as_slice() {
            [(v, a)]
                if a.total_cmp(&1.0).is_eq()
                    && expr.constant == 0.0
                    && self.model.vars.kind.get(v.index()) == Some(&VarKind::Binary) =>
            {
                Ok(Literal { var: *v, negated })
            }
            _ => Err(invalid(
                "リテラルは 0-1 変数 1 つ(か、その否定)にしてください",
            )),
        }
    }
}

fn invalid(reason: &str) -> BuildError {
    BuildError::InvalidArgument {
        reason: reason.to_owned(),
    }
}
