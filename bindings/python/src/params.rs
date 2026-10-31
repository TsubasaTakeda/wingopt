//! Python の値(`bool` / `int` / `float` / `str`)をパラメータの値に変換する。
//!
//! `bool` は `int` の派生なので先に判定する。関連:`solve.rs`。

use std::collections::BTreeMap;

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyString};
use wingopt_solver_api::ParamValue;

use crate::errors;

/// `{ID: 値}` の辞書をパラメータの値に変換する。
pub fn from_dict(params: Option<&Bound<'_, PyDict>>) -> PyResult<BTreeMap<String, ParamValue>> {
    let mut out = BTreeMap::new();
    let Some(params) = params else {
        return Ok(out);
    };
    for (key, value) in params.iter() {
        let id: String = key.extract()?;
        let converted = if value.is_instance_of::<PyBool>() {
            ParamValue::Feature(value.extract()?)
        } else if value.is_instance_of::<PyInt>() {
            ParamValue::Int(value.extract()?)
        } else if value.is_instance_of::<PyFloat>() {
            ParamValue::Float(value.extract()?)
        } else if value.is_instance_of::<PyString>() {
            ParamValue::Enum(value.extract::<String>()?.into())
        } else {
            let type_name = value.get_type().name()?;
            return Err(errors::config(format!(
                "パラメータ {id} の値は bool / int / float / str のいずれかです({type_name} が渡されました)"
            )));
        };
        out.insert(id, converted);
    }
    Ok(out)
}
