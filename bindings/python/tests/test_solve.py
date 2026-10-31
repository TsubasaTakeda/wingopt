"""求解(LP スタブ)・Config の検証・検証モード・@log_refiner の継承検索のテスト。

関連:toy.py、wingopt/solve.py、wingopt/config.py、wingopt/refine.py。
"""

from __future__ import annotations

from typing import Any

import pytest
from toy import PlanInput, ProductionPlan, sample_input

import wingopt
from wingopt import Config, Log, Status, Termination, find_refiner, log_refiner, solve


def test_stub_returns_error_status() -> None:
    log = solve(ProductionPlan(), sample_input())
    assert log.status is Status.ERROR
    assert log.termination is Termination.FAILED
    assert log.reason is not None and "未実装" in log.reason
    assert log.values is None and log.output is None
    assert log.violations is None  # 解が無いので未検証
    assert log.run_info.solver_id == "wingopt.lp"


@pytest.mark.parametrize("mode", ["off", "final", "all"])
def test_verify_modes_are_recorded(mode: str) -> None:
    log = solve(ProductionPlan(), sample_input(), config=Config(verify=mode))
    assert log.run_info.verify_mode == mode
    assert log.run_info.verify_secs >= 0.0


@pytest.mark.parametrize(
    "make",
    [
        lambda: Config(verify="full"),
        lambda: Config(threads=0),
        lambda: Config(time_limit=-1.0),
        lambda: Config(objectives=[{}]),
    ],
)
def test_invalid_config_values(make: Any) -> None:
    with pytest.raises(wingopt.ConfigError):
        make()


@pytest.mark.parametrize(
    "config",
    [
        Config(constraints={"nope": False}),
        Config(objectives=[{"missing": 1.0}]),
        Config(params={"lp.unknown": True}),
        Config(params={"lp.presolve": 3}),
    ],
)
def test_config_errors_before_solving(config: Config) -> None:
    with pytest.raises(wingopt.ConfigError):
        solve(ProductionPlan(), sample_input(), config=config)


def test_unknown_backend_is_rejected() -> None:
    with pytest.raises(wingopt.ConfigError):
        solve(ProductionPlan(), sample_input(), backend="other")


def test_verify_reports_violations_by_group_name() -> None:
    ir = ProductionPlan().build(sample_input(), Config(constraints={"demand": False})).build()
    # a=5 は demand(無効グループ)の上限 4 を超え、capacity は 5 + 2*2 = 9 > 8 で違反
    violations, secs = wingopt.verify(ir, [5.0, 2.0])
    by_group = {v.group: v.group_active for v in violations}
    assert by_group == {"capacity": True, "demand": False}
    assert secs >= 0.0
    feasible, _ = wingopt.verify(ir, [4.0, 2.0])
    assert feasible == []


class SpecialPlan(ProductionPlan):
    """@log_refiner の継承検索を確かめるための派生クラス。"""


def test_log_refiner_is_found_through_inheritance() -> None:
    @log_refiner(ProductionPlan, backend="wingopt.lp")
    def add_note(log: Log[Any], data: PlanInput) -> Log[Any]:
        log.reason = f"{log.reason} (refined)"
        return log

    assert find_refiner(SpecialPlan, "wingopt.lp") is add_note
    assert find_refiner(SpecialPlan, "other") is None
    log = solve(SpecialPlan(), sample_input())
    assert log.reason is not None and log.reason.endswith("(refined)")
