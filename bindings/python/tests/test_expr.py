"""配列の式(Expr)と制約(Constraint)のテスト:形・演算・行列積・取り出し・誤用の検出・求解。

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
    with pytest.raises(TypeError, match="between"):
        _ = 0 <= x <= 1  # 連鎖比較は黙って片側にならず、エラーにする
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
