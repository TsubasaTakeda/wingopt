//! wingopt-py:Python バインディングのネイティブモジュール `wingopt._core`。
//!
//! モデルの組み立て(`model.rs`)、求解と検証(`solve.rs`・`run.rs`)、例外(`errors.rs`)を Python に公開する。
//! 依存ルール:合成ルートとして全 wingopt クレートに依存してよい。公開 API を変えたら
//! `wingopt/_core.pyi` も更新する。

mod builder;
mod errors;
mod expr;
mod model;
mod params;
mod run;
mod solve;
mod verifying_observer;

use pyo3::prelude::*;

/// ネイティブモジュール `wingopt._core` の初期化。
#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("SCHEMA_VERSION", wingopt_ir::SCHEMA_VERSION)?;
    errors::register(m)?;
    m.add_class::<model::LinearExpr>()?;
    m.add_class::<expr::ExprArray>()?;
    m.add_class::<model::IrModel>()?;
    m.add_class::<builder::ModelBuilder>()?;
    m.add_function(wrap_pyfunction!(solve::engine_ids, m)?)?;
    m.add_function(wrap_pyfunction!(solve::engine_param_ids, m)?)?;
    m.add_function(wrap_pyfunction!(solve::validate_params, m)?)?;
    m.add_function(wrap_pyfunction!(solve::solve, m)?)?;
    m.add_function(wrap_pyfunction!(solve::verify, m)?)?;
    Ok(())
}
