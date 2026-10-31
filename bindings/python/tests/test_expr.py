"""配列の式(Expr)と制約(Constraint)のテスト:形・演算・行列積・取り出し・連鎖比較・誤用の検出・求解。

numpy には依存せず、tolist() を持つ配列の代わりに小さなクラスを使う。
関連:wingopt/expr.py、wingopt/model.py。
"""

from __future__ import annotations

import math

import pytest

import wingopt
from wingopt import Config, Model, NativeBackend


class Matrix:
    """numpy 風の配列(tolist() と .T を持つ)。"""

    def __init__(self, rows: list[list[float]]) -> None:
        self.rows = rows

    def tolist(self) -> list[list[float]]:
        return self.rows

    @property
    def T(self) -> Matrix:
        return Matrix([list(col) for col in zip(*self.rows, strict=True)])


def test_shapes_follow_numpy_rules() -> None:
    m = Model()
    x = m.add_vars("x", (2, 3))
    v = m.add_vars("v", 3)
    assert x.shape == (2, 3)
    assert x.T.shape == (3, 2)
    assert (x @ [1.0, 1.0, 1.0]).shape == (2,)
    assert ([1.0, 1.0] @ x).shape == (3,)
    assert (Matrix([[1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]) @ x).shape == (3, 3)
    assert ([1.0, 2.0, 3.0] @ v).shape == ()
    assert x.sum().shape == ()
    assert x[1].shape == (3,)
    assert x[:, 0].shape == (2,)
    assert x[0, 2].shape == ()
    assert x[0:2, 1:3].shape == (2, 2)


def test_values_are_evaluated_elementwise() -> None:
    m = Model()
    x = m.add_vars("x", (2, 2))
    values = [1.0, 2.0, 3.0, 4.0]  # 行優先
    assert x.value(values) == [[1.0, 2.0], [3.0, 4.0]]
    assert x.T.value(values) == [[1.0, 3.0], [2.0, 4.0]]
    assert (2 * x - 1).value(values) == [[1.0, 3.0], [5.0, 7.0]]
    assert ([1.0, 1.0] @ x).value(values) == [4.0, 6.0]
    assert (x @ [1.0, -1.0]).value(values) == [-1.0, -1.0]
    assert x.sum().value(values) == 10.0
    assert (x / 2)[1, 1].value(values) == 2.0


def test_misuse_is_reported() -> None:
    m = Model()
    x = m.add_vars("x", 2)
    with pytest.raises(TypeError):
        _ = x * x
    with pytest.raises(TypeError):
        _ = x @ x
    with pytest.raises(wingopt.BuildError):
        _ = x + m.add_vars("y", 3)
    with pytest.raises(wingopt.BuildError):
        m.add_constraint(x <= 1)  # グループ名も @constraint も無い
    with pytest.raises(wingopt.BuildError):
        m.add_term("obj", x)  # 目的項はスカラー


def test_matrix_constraint_model_is_solved() -> None:
    # 輸送問題:供給 s、需要 d、費用 C。X[i, j] は i から j への量
    # min Σ C∘X  s.t.  X @ 1 <= s(供給)、 Xᵀ @ 1 >= d(需要) と書ける(A.T @ X の形も試す)
    supply, demand = [30.0, 40.0], [20.0, 25.0, 15.0]
    cost = [[2.0, 4.0, 5.0], [3.0, 1.0, 7.0]]
    m = Model()
    x = m.add_vars("x", (2, 3))
    ones2, ones3 = [1.0, 1.0], [1.0, 1.0, 1.0]
    m.add_constraint(x @ ones3 <= supply, group="supply")
    m.add_constraint(Matrix([ones2]).T.T @ x >= [demand], group="demand")
    m.add_constraint(x[1, 2].between(0, 10), group="limit")
    m.add_term("cost", (x * cost).sum())
    m.add_level({"cost": 1.0})
    raw = NativeBackend("wingopt.lp").solve(m.build(), Config())
    assert raw["status"] == "optimal"
    # 手計算:需要 1 は供給 1(費用 1)から 25。需要 2 は供給 0(費用 5)から 15。
    # 供給 0 の残り 15 を需要 0 へ、需要 0 の残り 5 は供給 1(費用 3)から → 75 + 30 + 15 + 25 = 145
    assert math.isclose(raw["levels"][0]["value"], 145.0, abs_tol=1e-6)


def test_per_element_bounds() -> None:
    m = Model()
    x = m.add_vars("x", 3, lb=[0.0, 1.0, 2.0], ub=5.0)
    m.add_term("t", x.sum())
    m.add_level({"t": 1.0})
    raw = NativeBackend("wingopt.lp").solve(m.build(), Config())
    assert raw["solution"]["values"] == pytest.approx([0.0, 1.0, 2.0])
    with pytest.raises(wingopt.BuildError):
        Model().add_vars("y", 2, lb=[0.0])


def test_chained_comparisons_become_constraints() -> None:
    m = Model()
    x = m.add_vars("x", 3)
    y = m.add_vars("y", 3)
    # pytest は assert の中の連鎖比較を書き換えるので、連鎖は assert の外で作る
    # 定数で挟む連鎖は範囲制約 1 本(要素ごと)にまとまる
    ranged = 0 <= x <= [1, 2, 3]
    reversed_range = 5 >= x >= -1
    # 変数どうしを並べた連鎖は比較ごとの塊:0 <= x、x <= y、y <= 5
    mixed = 0 <= x <= y <= 5
    # スカラーの変数を何個でも並べられる
    scalars = 1 <= x[0] <= x[1] <= x[2] <= y[0] <= 10
    assert [(p.lower, p.upper) for p in ranged.parts] == [([0.0] * 3, [1.0, 2.0, 3.0])]
    assert len(reversed_range.parts) == 1
    assert len(mixed.parts) == 3
    assert len(scalars.parts) == 5
    rows = m.add_constraint(0 <= x <= y <= 5, x[:-1] <= x[1:], y.sum() == 6, group="chain")
    assert len(rows) == 3 * 3 + 2 + 1


def test_constraint_used_as_bool_is_reported() -> None:
    m = Model()
    x = m.add_vars("x", 2)
    with pytest.raises(TypeError, match="真偽値"):
        _ = (x[0] <= 1) and (x[1] <= 2)  # 真ん中の項を共有しない and は連鎖ではない
    if x[0] <= 1:  # if に使うと、次の比較か追加のときにエラーになる
        pass
    with pytest.raises(TypeError, match="真偽値"):
        m.add_constraint(x[1] >= 0, group="g")
    assert x.shape == (2,)
    m.add_constraint(x[1] >= 0, group="g")  # エラーの後は元どおり使える


def test_chained_constraints_are_solved() -> None:
    # min x2  s.t.  1 <= x0 <= x1 <= x2、 x0 + x1 + x2 >= 6 → x2 は平均 2 以上なので、x = (2, 2, 2)
    m = Model()
    x = m.add_vars("x", 3, lb=-math.inf)
    m.add_constraint(1 <= x[0] <= x[1] <= x[2], x.sum() >= 6, group="order")
    m.add_term("top", x[2])
    m.add_level({"top": 1.0})
    for backend in ["wingopt.lp", "wingopt.mip"]:
        raw = NativeBackend(backend).solve(m.build(), Config(verify="final"))
        assert raw["status"] == "optimal"
        assert raw["solution"]["values"] == pytest.approx([2.0, 2.0, 2.0], abs=1e-6)
