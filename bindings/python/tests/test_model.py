"""モデル構築とファイル入出力(.wopt / .wopt.json)のテスト。

関連:toy.py、wingopt/model.py、wingopt/formulation.py。
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from toy import ProductionPlan, sample_input

import wingopt
from wingopt import Config, Model


def test_build_toy_model() -> None:
    ir = ProductionPlan().build(sample_input(), Config()).build()
    assert ir.num_vars == 2
    assert ir.num_constraints == 3  # capacity 1 本 + demand 2 本
    assert ir.group_names == ["capacity", "demand"]
    assert ir.term_names == ["profit"]


def test_registered_names_follow_definition_order() -> None:
    assert ProductionPlan.constraint_names() == ["capacity", "demand"]
    assert ProductionPlan.term_names() == ["profit"]


@pytest.mark.parametrize("suffix", [".wopt.json", ".wopt"])
def test_write_and_read_roundtrip(tmp_path: Path, suffix: str) -> None:
    model = ProductionPlan().build(sample_input(), Config(constraints={"demand": False}))
    path = str(tmp_path / f"plan{suffix}")
    model.write(path)
    back = Model.read(path)
    assert back.to_json() == model.build().to_json()
    assert json.loads(back.to_json())["groups"]["active"] == [True, False]


def test_build_errors_are_reported() -> None:
    m = Model()
    m.add_var("x")
    m.add_var("x")
    with pytest.raises(wingopt.BuildError):
        m.build()
    with pytest.raises(wingopt.BuildError):
        Model().add_var("y", lb=2.0, ub=1.0)
    with pytest.raises(wingopt.BuildError):
        Model().add_linear(Model().linear([0], [1.0]))  # @constraint の外
    with pytest.raises(wingopt.FormatError):
        Model().write("model.txt")
