//! モデルの組み立てとファイル入出力の Python クラス(`LinearExpr`・`ModelBuilder`・`IrModel`)。
//!
//! 式は変数 ID と係数の列でまとめて受け取り、Python 側で項ごとのオブジェクトを作らない。
//! 関連:`wingopt/model.py`(これらを包む Python 側の `Model`)、`wingopt/_core.pyi`。

use std::fs::File;
use std::io::{BufReader, BufWriter, Write};

use pyo3::prelude::*;
use wingopt_formats::{ReadLimits, read_json, read_native, write_json, write_native};
use wingopt_ir::{Model, VarId};

use crate::errors;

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

fn is_json(path: &str) -> PyResult<bool> {
    match (path.strip_suffix(".wopt.json"), path.strip_suffix(".wopt")) {
        (Some(_), _) => Ok(true),
        (None, Some(_)) => Ok(false),
        (None, None) => Err(errors::format(format!(
            "{path}: 拡張子は .wopt か .wopt.json にしてください"
        ))),
    }
}
