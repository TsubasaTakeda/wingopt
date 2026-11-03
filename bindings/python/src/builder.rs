//! モデルの組み立て役の Python クラス(`ModelBuilder`)。変数・グループ・線形制約・目的項に加え、
//! 線形以外の制約(大域制約・論理制約・スケジューリング)を足す。
//!
//! 関連:`model.rs`(`LinearExpr`・`IrModel`)、`wingopt/model.py` と `wingopt/global_constraints.py`(包む側)。

use pyo3::prelude::*;
use wingopt_ir::{GroupId, IntervalId, Sense, VarId, VarKind};

use crate::errors;
use crate::expr::ExprArray;
use crate::model::{IrModel, LinearExpr};

/// `wingopt_modeler::ModelBuilder` の包み。`build` は 1 回だけ呼べる。
#[pyclass(module = "wingopt._core")]
pub struct ModelBuilder {
    inner: Option<wingopt_modeler::ModelBuilder>,
}

impl ModelBuilder {
    fn builder(&mut self) -> PyResult<&mut wingopt_modeler::ModelBuilder> {
        self.inner
            .as_mut()
            .ok_or_else(|| errors::build("build() 済みの ModelBuilder は変更できません"))
    }
}

#[pymethods]
impl ModelBuilder {
    #[new]
    fn new() -> Self {
        Self {
            inner: Some(wingopt_modeler::ModelBuilder::new()),
        }
    }

    fn add_var(&mut self, name: &str, kind: &str, lb: f64, ub: f64) -> PyResult<u32> {
        let kind = match kind {
            "continuous" => VarKind::Continuous,
            "integer" => VarKind::Integer,
            "binary" => VarKind::Binary,
            _ => return Err(errors::build(format!("未知の変数種別 {kind}"))),
        };
        let id = self.builder()?.add_var(name, kind, lb, ub);
        Ok(id.map_err(errors::build)?.0)
    }

    fn add_group(&mut self, name: &str) -> PyResult<u32> {
        Ok(self.builder()?.add_group(name).map_err(errors::build)?.0)
    }

    fn set_group_active(&mut self, name: &str, active: bool) -> PyResult<()> {
        let builder = self.builder()?;
        builder
            .set_group_active(name, active)
            .map_err(errors::build)
    }

    fn add_linear(
        &mut self,
        group: u32,
        expr: &LinearExpr,
        lower: f64,
        upper: f64,
    ) -> PyResult<u32> {
        let group = GroupId(group);
        let id = self.builder()?.add_linear(group, &expr.inner, lower, upper);
        Ok(id.map_err(errors::build)?.index)
    }

    /// 配列の式 `expr` の各要素を、グループ `group` の制約 `lower[i] <= expr[i] <= upper[i]` として追加する。
    fn add_linear_array(
        &mut self,
        group: u32,
        expr: &ExprArray,
        lower: Vec<f64>,
        upper: Vec<f64>,
    ) -> PyResult<Vec<u32>> {
        if lower.len() != expr.size() || upper.len() != expr.size() {
            return Err(errors::build("上下限の数が式の要素数と合いません"));
        }
        let group = GroupId(group);
        let builder = self.builder()?;
        let bounds = lower.into_iter().zip(upper);
        (0..expr.size())
            .zip(bounds)
            .map(|(i, (lo, up))| {
                let terms = expr.terms(i).map(|(v, a)| (VarId(v), a));
                let e = wingopt_modeler::LinearExpr::from_terms(terms, expr.constant_at(i));
                let id = builder.add_linear(group, &e, lo, up);
                Ok(id.map_err(errors::build)?.index)
            })
            .collect()
    }

    /// `exprs` の値が全て異なる(`all_different`)。
    fn add_all_different(
        &mut self,
        group: u32,
        exprs: Vec<PyRef<'_, LinearExpr>>,
    ) -> PyResult<u32> {
        let exprs = inner(exprs);
        let c = self.builder()?.add_all_different(GroupId(group), &exprs);
        Ok(c.map_err(errors::build)?.index)
    }

    /// `array[index]` を値に取る補助の変数を作り、その ID を返す(element)。
    fn add_element(
        &mut self,
        group: u32,
        index: &LinearExpr,
        array: Vec<PyRef<'_, LinearExpr>>,
    ) -> PyResult<u32> {
        let array = inner(array);
        let r = self
            .builder()?
            .add_element(GroupId(group), &index.inner, &array);
        Ok(r.map_err(errors::build)?.0)
    }

    /// 定数の配列 `values[index]` を値に取る補助の変数を作り、その ID を返す(table に直す)。
    fn add_element_constants(
        &mut self,
        group: u32,
        index: &LinearExpr,
        values: Vec<f64>,
    ) -> PyResult<u32> {
        let r = self
            .builder()?
            .add_element_constants(GroupId(group), &index.inner, values);
        Ok(r.map_err(errors::build)?.0)
    }

    /// `exprs` の値の組が `tuples` のどれかに一致する(table)。
    fn add_table(
        &mut self,
        group: u32,
        exprs: Vec<PyRef<'_, LinearExpr>>,
        tuples: Vec<Vec<f64>>,
    ) -> PyResult<u32> {
        let exprs = inner(exprs);
        let c = self.builder()?.add_table(GroupId(group), &exprs, tuples);
        Ok(c.map_err(errors::build)?.index)
    }

    /// リテラル `(式, 否定するか)` のどれか 1 つ以上が真(節)。
    fn add_clause(
        &mut self,
        group: u32,
        literals: Vec<(PyRef<'_, LinearExpr>, bool)>,
    ) -> PyResult<u32> {
        let owned: Vec<_> = literals
            .into_iter()
            .map(|(e, n)| (e.inner.clone(), n))
            .collect();
        let literals: Vec<_> = owned.iter().map(|(e, n)| (e, *n)).collect();
        let c = self.builder()?.add_clause(GroupId(group), &literals);
        Ok(c.map_err(errors::build)?.index)
    }

    /// 「リテラルが真なら `lower <= expr <= upper`」(指示制約)。
    fn add_indicator(
        &mut self,
        group: u32,
        literal: (PyRef<'_, LinearExpr>, bool),
        expr: &LinearExpr,
        lower: f64,
        upper: f64,
    ) -> PyResult<u32> {
        let (expr_of, negated) = literal;
        let literal = (&expr_of.inner, negated);
        let builder = self.builder()?;
        let c = builder.add_indicator(GroupId(group), literal, &expr.inner, lower, upper);
        Ok(c.map_err(errors::build)?.index)
    }

    /// 区間 `[start, start + size)` を足し、その ID を返す。`presence` が偽なら区間は制約から外れる。
    #[pyo3(signature = (group, start, size, presence = None))]
    fn add_interval(
        &mut self,
        group: u32,
        start: &LinearExpr,
        size: f64,
        presence: Option<(PyRef<'_, LinearExpr>, bool)>,
    ) -> PyResult<u32> {
        let owned = presence.map(|(e, n)| (e.inner.clone(), n));
        let presence = owned.as_ref().map(|(e, n)| (e, *n));
        let k = self
            .builder()?
            .add_interval(GroupId(group), &start.inner, size, presence);
        Ok(k.map_err(errors::build)?.0)
    }

    /// 区間どうしが重ならない(`no_overlap`)。
    fn add_no_overlap(&mut self, group: u32, intervals: Vec<u32>) -> PyResult<u32> {
        let ids: Vec<IntervalId> = intervals.into_iter().map(IntervalId).collect();
        let c = self.builder()?.add_no_overlap(GroupId(group), &ids);
        Ok(c.map_err(errors::build)?.index)
    }

    /// 各時刻で、区間の需要の和が `capacity` 以下(cumulative)。`tasks` は `(区間, 需要)`。
    fn add_cumulative(
        &mut self,
        group: u32,
        tasks: Vec<(u32, f64)>,
        capacity: f64,
    ) -> PyResult<u32> {
        let tasks: Vec<_> = tasks.into_iter().map(|(k, d)| (IntervalId(k), d)).collect();
        let c = self
            .builder()?
            .add_cumulative(GroupId(group), &tasks, capacity);
        Ok(c.map_err(errors::build)?.index)
    }

    fn add_term(&mut self, name: &str, expr: &LinearExpr) -> PyResult<u32> {
        let id = self.builder()?.add_term(name, &expr.inner);
        Ok(id.map_err(errors::build)?.0)
    }

    fn add_level(&mut self, weights: Vec<(String, f64)>) -> PyResult<()> {
        self.builder()?.add_level(weights);
        Ok(())
    }

    fn set_sense(&mut self, sense: &str) -> PyResult<()> {
        let sense = match sense {
            "minimize" => Sense::Minimize,
            "maximize" => Sense::Maximize,
            _ => {
                return Err(errors::build(format!(
                    "sense は minimize か maximize です: {sense}"
                )));
            }
        };
        self.builder()?.set_sense(sense);
        Ok(())
    }

    fn build(&mut self) -> PyResult<IrModel> {
        let builder = self
            .inner
            .take()
            .ok_or_else(|| errors::build("build() は 1 回だけ呼べます"))?;
        Ok(IrModel {
            inner: builder.build().map_err(errors::build)?,
        })
    }
}

/// Python の `LinearExpr` の列を、モデラーの式の列にする。
fn inner(exprs: Vec<PyRef<'_, LinearExpr>>) -> Vec<wingopt_modeler::LinearExpr> {
    exprs.into_iter().map(|e| e.inner.clone()).collect()
}
