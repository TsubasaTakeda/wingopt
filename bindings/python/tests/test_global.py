"""線形以外の制約(大域制約・論理制約・スケジューリング)を組み立て、CP エンジンで解くテスト。

検証モード final で解くので、返った解は検証器で違反が無いことも確かめている。
関連:wingopt/global_constraints.py、crates/solver/engines/cp/。
"""

from __future__ import annotations

from typing import Any

import pytest

import wingopt
from wingopt import Config, Model, NativeBackend


def solve_cp(m: Model) -> dict[str, Any]:
    return NativeBackend("wingopt.cp").solve(m.build(), Config(verify="final"))


def test_queens_with_all_different_on_expressions() -> None:
    # q_i、q_i + i、q_i − i がそれぞれ全て異なる(式の補助の変数は Rust 側が作る)
    n = 6
    m = Model()
    q = m.add_vars("q", n, kind="integer", ub=n - 1)
    m.add_all_different(q, group="rows")
    m.add_all_different([q[i] + i for i in range(n)], group="diag")
    m.add_all_different([q[i] - i for i in range(n)], group="anti")
    raw = solve_cp(m)
    assert raw["status"] == "optimal"
    rows = [round(v) for v in raw["solution"]["values"][:n]]
    assert len({r + i for i, r in enumerate(rows)}) == n
    assert len({r - i for i, r in enumerate(rows)}) == n


def test_element_with_constant_costs() -> None:
    # 費用表 cost[x](定数の配列は table に直る)を、x ≥ 1 の範囲で最小化する → x = 2、費用 2
    m = Model()
    x = m.add_var("x", kind="integer", lb=1, ub=3)
    cost = m.add_element(x, [9, 7, 2, 5], group="cost")
    m.add_term("cost", cost)
    m.add_level({"cost": 1.0})
    raw = solve_cp(m)
    assert raw["status"] == "optimal"
    assert raw["levels"][0]["value"] == pytest.approx(2.0)
    assert raw["solution"]["values"][0] == pytest.approx(2.0)


def test_scheduling_with_optional_intervals_and_logic() -> None:
    # 仕事を機械 A(長さ 4)か機械 B(長さ 2、時刻 3 から)のどちらかで行い、
    # もう 1 つの仕事(長さ 3)と重ねない。
    # 終了 e の最小は、もう 1 つを先に [0, 3)、仕事を A で [3, 7) か B で [3, 5) → B を選んで 5
    m = Model()
    on_a = m.add_var("on_a", kind="binary", ub=1)
    on_b = m.add_var("on_b", kind="binary", ub=1)
    sa = m.add_var("sa", kind="integer", ub=20)
    sb = m.add_var("sb", kind="integer", lb=3, ub=20)
    so = m.add_var("so", kind="integer", ub=20)
    end = m.add_var("end", kind="integer", ub=40)
    task_a = m.add_interval(sa, 4, presence=on_a, group="machine")
    task_b = m.add_interval(sb, 2, presence=on_b, group="machine")
    other = m.add_interval(so, 3, group="machine")
    m.add_no_overlap([task_a, task_b, other], group="machine")
    m.add_clause([on_a, on_b], group="choose")
    m.add_clause([~on_a, ~on_b], group="choose")
    m.add_indicator(on_a, end >= task_a.end, group="end")
    m.add_indicator(on_b, end >= task_b.end, group="end")
    m.add_constraint(end >= other.end, group="end")
    m.add_cumulative([task_a, task_b, other], [1, 1, 1], 1, group="machine")
    m.add_term("end", end)
    m.add_level({"end": 1.0})
    raw = solve_cp(m)
    assert raw["status"] == "optimal"
    assert raw["levels"][0]["value"] == pytest.approx(5.0)
    values = raw["solution"]["values"]
    assert values[1] == pytest.approx(1.0)


def test_table_and_infeasible_models() -> None:
    m = Model()
    x = m.add_vars("x", 2, kind="integer", ub=3)
    m.add_table(x, [(0, 1), (2, 3)], group="pairs")
    m.add_constraint(x[0] >= 1, group="pairs")
    raw = solve_cp(m)
    assert raw["status"] == "optimal"
    assert raw["solution"]["values"] == [2.0, 3.0]

    m = Model()
    y = m.add_vars("y", 3, kind="integer", ub=1)
    m.add_all_different(y, group="pigeons")
    assert solve_cp(m)["status"] == "infeasible"


def test_global_constraints_are_checked_and_rejected_by_other_engines() -> None:
    m = Model()
    x = m.add_var("x", kind="integer", ub=3)
    c = m.add_var("c", ub=3.0)
    with pytest.raises(wingopt.BuildError):
        m.add_clause([x], group="g")
    with pytest.raises(wingopt.BuildError):
        m.add_all_different([x, c], group="g")
    with pytest.raises(wingopt.BuildError):
        m.add_all_different([x, x + 1])  # グループの指定が無い
    m.add_all_different([x, x + 1], group="g")
    assert "wingopt.cp" in wingopt._core.engine_ids()
    with pytest.raises(wingopt.UnsupportedError):
        NativeBackend("wingopt.mip").solve(m.build(), Config())


def test_local_search_finds_queens() -> None:
    # 同じモデルを局所探索エンジンで解く(目的が無いので最初の実行可能な解で optimal)
    n = 8
    m = Model()
    q = m.add_vars("q", n, kind="integer", ub=n - 1)
    m.add_all_different(q, group="rows")
    m.add_all_different([q[i] + i for i in range(n)], group="diag")
    m.add_all_different([q[i] - i for i in range(n)], group="anti")
    raw = NativeBackend("wingopt.ls").solve(m.build(), Config(verify="final", seed=1))
    assert raw["status"] == "optimal"
    assert raw["violations"] == []
