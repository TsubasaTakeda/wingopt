"""求解(LP エンジン)・Config の検証・検証モード・@log_refiner の継承検索のテスト。

関連:toy.py、wingopt/solve.py、wingopt/config.py、wingopt/log.py。
"""

from __future__ import annotations

from typing import Any

import pytest
from toy import PlanInput, ProductionPlan, sample_input

import wingopt
from wingopt import Config, Log, Status, Termination, find_refiner, log_refiner, solve


def test_toy_problem_is_solved_to_optimality() -> None:
    # 利益 3a + 2b を、作業時間 a + 2b <= 8・需要 a <= 4・b <= 3 のもとで最大化 → a = 4, b = 2、16
    log = solve(ProductionPlan(), sample_input())
    assert log.status is Status.OPTIMAL
    assert log.termination is Termination.COMPLETED
    assert log.levels[0].value == pytest.approx(16.0)
    assert log.levels[0].gap == 0.0
    assert log.output is not None
    assert log.output.units == pytest.approx({"a": 4.0, "b": 2.0})
    assert log.violations == []  # 検証して違反なし
    assert log.run_info.solver_id == "wingopt.lp"


@pytest.mark.parametrize("mode", ["off", "final", "all"])
def test_verify_modes_are_recorded(mode: str) -> None:
    log = solve(ProductionPlan(), sample_input(), config=Config(verify=mode))
    info = log.run_info
    assert info.verify_mode == mode
    assert info.verify_secs >= 0.0
    # off は未検証(None)。final は最終解だけ、all は暫定解(イベント)と最終解を検証する
    expected: tuple[list[wingopt.Violation] | None, int] = {
        "off": (None, 0),
        "final": ([], 1),
        "all": ([], 2),
    }[mode]
    assert (log.violations, info.verified_solutions) == expected
    assert (info.verify_secs > 0.0) == (mode != "off")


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
        log.reason = "refined"
        return log

    assert find_refiner(SpecialPlan, "wingopt.lp") is add_note
    assert find_refiner(SpecialPlan, "other") is None
    log = solve(SpecialPlan(), sample_input())
    assert log.reason == "refined"


@pytest.mark.parametrize(
    ("params", "algorithm", "method", "pricing"),
    [
        ({}, "simplex", "auto", "dantzig"),
        ({"lp.pricing": "bland"}, "simplex", "auto", "bland"),
        ({"lp.algorithm": "ipm"}, "ipm", "mehrotra", "auto"),
        (
            {"lp.algorithm": "ipm", "lp.ipm.method": "path_following"},
            "ipm",
            "path_following",
            "auto",
        ),
        (
            {"lp.algorithm": "ipm", "lp.ipm.method": "affine_scaling"},
            "ipm",
            "affine_scaling",
            "auto",
        ),
    ],
)
def test_every_algorithm_solves_the_toy_and_records_its_choice(
    params: dict[str, bool | int | float | str], algorithm: str, method: str, pricing: str
) -> None:
    log = solve(ProductionPlan(), sample_input(), config=Config(params=params))
    assert log.status is Status.OPTIMAL
    assert log.levels[0].value == pytest.approx(16.0, abs=1e-6)
    # auto はエンジンが実際に選んだものに置き換わって記録される
    assert log.run_info.params["lp.algorithm"] == algorithm
    assert log.run_info.params["lp.ipm.method"] == method
    assert log.run_info.params["lp.pricing"] == pricing
