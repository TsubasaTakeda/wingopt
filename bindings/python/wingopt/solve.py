"""求解の入口 solve と、任意の解の検証 verify。

流れ:設定の検証 → build → IR → (ネイティブで)Capability 照合・solve・verify → Log 変換 → get_sol。
関連:formulation.py、backend.py、refine.py。
"""

from __future__ import annotations

import json
from typing import Any, TypeVar

from wingopt import _core
from wingopt.backend import Backend, BackendFactory
from wingopt.config import Config
from wingopt.formulation import Formulation
from wingopt.log import Log, Violation
from wingopt.refine import refine, violation_from_native

In = TypeVar("In")
Out = TypeVar("Out")


def solve(
    formulation: Formulation[In, Out],
    data: In,
    backend: str | Backend = "wingopt.lp",
    config: Config | None = None,
) -> Log[Out]:
    """定式化 formulation を入力 data で組み立てて解き、Log を返す。

    設定の誤りは求解前に ConfigError、エンジンの非対応は UnsupportedError を送出する。
    """
    config = config or Config()
    engine = BackendFactory.create(backend) if isinstance(backend, str) else backend
    config.validate_names(formulation.constraint_names(), formulation.term_names())
    engine.validate(config)

    ir = formulation.build(data, config).build()
    raw = engine.solve(ir, config)
    log: Log[Out] = refine(raw, formulation, data, engine.id, ir.group_names)
    if log.values is not None:
        log.output = formulation.get_sol(log.values, data)
    return log


def verify(model: _core.IrModel, values: list[float]) -> tuple[list[Violation], float]:
    """任意の解を検証し、(違反の一覧, 検証にかかった秒数) を返す。無効グループの違反も含む。"""
    raw: dict[str, Any] = json.loads(_core.verify(model, values))
    names = model.group_names
    violations = [violation_from_native(v, names) for v in raw["violations"]]
    return violations, float(raw["elapsed_secs"])
