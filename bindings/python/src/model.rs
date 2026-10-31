//! モデルの組み立てとファイル入出力の Python クラス(`LinearExpr`・`ModelBuilder`・`IrModel`)。
//!
//! 式は変数 ID と係数の列でまとめて受け取り、Python 側で項ごとのオブジェクトを作らない。
//! 関連:`wingopt/model.py`(これらを包む Python 側の `Model`)、`wingopt/_core.pyi`。

use std::fs::File;
use std::io::{BufReader, BufWriter, Write};

use pyo3::prelude::*;
use wingopt_formats::{ReadLimits, read_json, read_native, write_json, write_native};
use wingopt_ir::{Model, Sense, VarId, VarKind};

use crate::errors;
use crate::expr::ExprArray;

/// 線形式(変数 ID と係数の列+定数項)。
#[pyclass(module = "wingopt._core", frozen)]
#[derive(Clone)]
pub struct LinearExpr {
    pub(crate) inner: wingopt_modeler::LinearExpr,
}

impl LinearExpr {
    pub(crate) fn from_inner(inner: wingopt_modeler::LinearExpr) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl LinearExpr {
    #[new]
    #[pyo3(signature = (vars, coefs, constant = 0.0))]
    fn new(vars: Vec<u32>, coefs: Vec<f64>, constant: f64) -> PyResult<Self> {
        if vars.len() != coefs.len() {
            return Err(errors::build(format!(
                "変数の数 {} と係数の数 {} が一致しません",
                vars.len(),
                coefs.len()
            )));
        }
        let terms = vars.into_iter().map(VarId).zip(coefs);
        Ok(Self {
            inner: wingopt_modeler::LinearExpr::from_terms(terms, constant),
        })
    }

    fn __len__(&self) -> usize {
        self.inner.terms.len()
    }
}

/// 組み立て済みの IR モデル。
#[pyclass(module = "wingopt._core", frozen)]
pub struct IrModel {
    pub(crate) inner: Model,
}

#[pymethods]
impl IrModel {
    /// ファイルから読む(形式は拡張子 `.wopt` / `.wopt.json` で決まる)。
    #[staticmethod]
    fn read(path: &str) -> PyResult<Self> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let model = if is_json(path)? {
            read_json(reader, ReadLimits::default())
        } else {
            read_native(reader, ReadLimits::default())
        };
        Ok(Self {
            inner: model.map_err(errors::format)?,
        })
    }

    /// ファイルに書く(形式は拡張子 `.wopt` / `.wopt.json` で決まる)。
    fn write(&self, path: &str) -> PyResult<()> {
        let json = is_json(path)?;
        let mut writer = BufWriter::new(File::create(path)?);
        let written = if json {
            write_json(&self.inner, &mut writer)
        } else {
            write_native(&self.inner, &mut writer)
        };
        written.map_err(errors::format)?;
        writer.flush()?;
        Ok(())
    }

    /// モデル全体の JSON(`.wopt.json` と同じ内容)。
    fn to_json(&self) -> PyResult<String> {
        let mut bytes = Vec::new();
        write_json(&self.inner, &mut bytes).map_err(errors::format)?;
        String::from_utf8(bytes).map_err(errors::format)
    }

    #[getter]
    fn num_vars(&self) -> usize {
        self.inner.vars.len()
    }

    #[getter]
    fn num_constraints(&self) -> usize {
        self.inner.linear.len()
    }

    #[getter]
    fn group_names(&self) -> Vec<String> {
        self.inner.groups.name.clone()
    }

    #[getter]
    fn term_names(&self) -> Vec<String> {
        let terms = &self.inner.objective.terms;
        terms.name.clone()
    }
}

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
        let group = wingopt_ir::GroupId(group);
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
        let group = wingopt_ir::GroupId(group);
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

fn is_json(path: &str) -> PyResult<bool> {
    match (path.strip_suffix(".wopt.json"), path.strip_suffix(".wopt")) {
        (Some(_), _) => Ok(true),
        (None, Some(_)) => Ok(false),
        (None, None) => Err(errors::format(format!(
            "{path}: 拡張子は .wopt か .wopt.json にしてください"
        ))),
    }
}
