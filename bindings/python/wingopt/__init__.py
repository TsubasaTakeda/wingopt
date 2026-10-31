"""wingopt:Rust で 0 から自作する最適化モデラー・ソルバーの Python バインディング。

公開 API をここで再エクスポートする。使い方は docs/book/src/python/ を参照。
関連:formulation.py(定式化)、solve.py(求解)、log.py(結果)。
"""

from wingopt._core import (
    SCHEMA_VERSION,
    BuildError,
    ConfigError,
    FormatError,
    IrModel,
    LinearExpr,
    UnsupportedError,
    __version__,
)
from wingopt.backend import Backend, BackendFactory, NativeBackend
from wingopt.config import Config
from wingopt.formulation import Formulation, constraint, objective_term
from wingopt.log import Event, LevelResult, Log, RunInfo, Status, Termination, Violation
from wingopt.model import Model
from wingopt.refine import find_refiner, log_refiner
from wingopt.solve import solve, verify

__all__ = [
    "SCHEMA_VERSION",
    "Backend",
    "BackendFactory",
    "BuildError",
    "Config",
    "ConfigError",
    "Event",
    "FormatError",
    "Formulation",
    "IrModel",
    "LevelResult",
    "LinearExpr",
    "Log",
    "Model",
    "NativeBackend",
    "RunInfo",
    "Status",
    "Termination",
    "UnsupportedError",
    "Violation",
    "__version__",
    "constraint",
    "find_refiner",
    "log_refiner",
    "objective_term",
    "solve",
    "verify",
]
