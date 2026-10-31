//! Python に公開する例外(`ConfigError`・`UnsupportedError`・`BuildError`・`FormatError`)と変換。
//!
//! いずれも `ValueError` の派生で、`wingopt/__init__.py` から再エクスポートする。関連:`wingopt/_core.pyi`。

use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

create_exception!(
    _core,
    ConfigError,
    PyValueError,
    "設定(Config・パラメータ)の誤り。求解前に送出する。"
);
create_exception!(
    _core,
    UnsupportedError,
    PyValueError,
    "エンジンがモデルの要素に対応していない。"
);
create_exception!(
    _core,
    BuildError,
    PyValueError,
    "モデル構築の誤り(名前の重複・不正な上下限など)。"
);
create_exception!(
    _core,
    FormatError,
    PyValueError,
    "IR ファイルの読み書きの誤り。"
);

/// 例外をモジュールに登録する。
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("ConfigError", py.get_type::<ConfigError>())?;
    m.add("UnsupportedError", py.get_type::<UnsupportedError>())?;
    m.add("BuildError", py.get_type::<BuildError>())?;
    m.add("FormatError", py.get_type::<FormatError>())?;
    Ok(())
}

/// 設定の誤りを `ConfigError` にする。
pub fn config(e: impl std::fmt::Display) -> PyErr {
    ConfigError::new_err(e.to_string())
}

/// モデル構築の誤りを `BuildError` にする。
pub fn build(e: impl std::fmt::Display) -> PyErr {
    BuildError::new_err(e.to_string())
}

/// 読み書きの誤りを `FormatError` にする。
pub fn format(e: impl std::fmt::Display) -> PyErr {
    FormatError::new_err(e.to_string())
}
