"""Python 側のモデル Model。ネイティブの ModelBuilder を包み、式の構築は Rust に任せる。

変数は形付きの式(Expr)として作り、演算子で組み立てた制約を add_constraint で追加する。
大域制約・論理制約・スケジューリングの制約は add_*(global_constraints.py)で追加する。
制約は「現在の制約グループ」(Formulation.build が切り替える)か、名前で指定したグループに入る。
write / read で .wopt / .wopt.json を読み書きする。関連:expr.py、_core.pyi、formulation.py。
"""

from __future__ import annotations

import math
from collections.abc import Iterator, Mapping, Sequence
from contextlib import contextmanager
from itertools import product

from wingopt import _core
from wingopt.expr import Expr, to_array
from wingopt.global_constraints import GlobalConstraintsMixin
from wingopt.linear_constraint import Constraint, ensure_no_pending

VarKind = str  # "continuous" | "integer" | "binary"


class Model(GlobalConstraintsMixin):
    """モデルの組み立て役。

    >>> m = Model()
    >>> x = m.add_vars("x", (2, 3), ub=1.0)
    >>> _ = m.add_constraint(x.sum() <= 4, group="cap")
    >>> _ = m.add_constraint([[1, 1]] @ x <= [[1, 1, 1]], group="col")
    >>> m.build().num_constraints
    4
    """

    def __init__(self) -> None:
        self._builder = _core.ModelBuilder()
        self._group: int | None = None
        self._groups: dict[str, int] = {}
        self._built: _core.IrModel | None = None

    def add_var(
        self, name: str, kind: VarKind = "continuous", lb: float = 0.0, ub: float = math.inf
    ) -> Expr:
        """変数を 1 つ追加し、その変数を表すスカラーの式を返す。"""
        var_id = self._builder.add_var(name, kind, lb, ub)
        return Expr(_core.ExprArray.from_vars([var_id], []))

    def add_vars(
        self,
        prefix: str,
        shape: int | tuple[int, ...],
        kind: VarKind = "continuous",
        lb: float | Sequence[float] = 0.0,
        ub: float | Sequence[float] = math.inf,
    ) -> Expr:
        """形 `shape` の変数の配列を追加する。名前は `prefix[i]`・`prefix[i,j]`。

        上下限は全要素に共通の数か、要素ごとの値(行優先に並べた列、または同じ形の入れ子のリスト)。
        """
        dims = (shape,) if isinstance(shape, int) else tuple(shape)
        indices = list(product(*(range(d) for d in dims)))
        lbs, ubs = _per_element(lb, len(indices)), _per_element(ub, len(indices))
        ids = []
        for k, index in enumerate(indices):
            label = ",".join(str(i) for i in index)
            ids.append(self._builder.add_var(f"{prefix}[{label}]", kind, lbs[k], ubs[k]))
        return Expr(_core.ExprArray.from_vars(ids, list(dims)))

    def add_constraint(self, *constraints: Constraint, group: str | None = None) -> list[int]:
        """制約(配列なら要素ごと、連鎖比較なら各比較)を追加し、制約の添字を返す。複数を一度に渡せる。

        グループは `group` で名前を指定するか、@constraint のメソッドの中なら省略できる。
        """
        ensure_no_pending()
        group_id = self._resolve_group(group)
        rows: list[int] = []
        for constraint in constraints:
            for part in constraint.parts:
                rows += self._builder.add_linear_array(
                    group_id, part.expr.core, part.lower, part.upper
                )
        return rows

    def linear(
        self, vars: Sequence[int], coefs: Sequence[float], constant: float = 0.0
    ) -> _core.LinearExpr:
        """変数 ID と係数の列から線形式を作る(低水準の API。通常は Expr の演算子を使う)。"""
        return _core.LinearExpr(vars, coefs, constant)

    def add_linear(
        self, expr: _core.LinearExpr, lower: float = -math.inf, upper: float = math.inf
    ) -> int:
        """現在の制約グループに `lower <= expr <= upper` を追加する(低水準の API)。"""
        if self._group is None:
            raise _core.BuildError("制約は @constraint のメソッドの中で追加してください")
        return self._builder.add_linear(self._group, expr, lower, upper)

    def _resolve_group(self, group: str | None) -> int:
        """名前で指定したグループか、@constraint のメソッドの中なら現在のグループの ID。"""
        if group is not None:
            return self._group_id(group)
        if self._group is not None:
            return self._group
        raise _core.BuildError(
            "グループ名を指定するか、@constraint のメソッドの中で追加してください"
        )

    def _group_id(self, name: str) -> int:
        if name not in self._groups:
            self._groups[name] = self._builder.add_group(name)
        return self._groups[name]

    @contextmanager
    def group(self, name: str) -> Iterator[None]:
        """この中で追加した制約を、制約グループ `name` に入れる。"""
        self._group = self._group_id(name)
        try:
            yield
        finally:
            self._group = None

    def add_term(self, name: str, expr: _core.LinearExpr | Expr) -> int:
        """目的項を登録する。`Expr` はスカラー(要素 1 つ)であること。"""
        if isinstance(expr, Expr):
            if expr.size != 1:
                raise _core.BuildError(
                    f"目的項はスカラーの式です(形 {expr.shape})。.sum() を使ってください"
                )
            expr = expr.core.element(0)
        return self._builder.add_term(name, expr)

    def add_level(self, weights: Mapping[str, float]) -> None:
        """辞書式目的のレベルを末尾(優先度が最も低い位置)に追加する。"""
        self._builder.add_level(list(weights.items()))

    def set_sense(self, sense: str) -> None:
        """最適化の向き("minimize" / "maximize")を設定する。"""
        self._builder.set_sense(sense)

    def set_group_active(self, name: str, active: bool) -> None:
        """制約グループの有効・無効を切り替える。"""
        self._builder.set_group_active(name, active)

    def build(self) -> _core.IrModel:
        """名前の整合性を検査して IR を作る。2 回目以降は同じ IR を返す。"""
        ensure_no_pending()
        if self._built is None:
            self._built = self._builder.build()
        return self._built

    def write(self, path: str) -> None:
        """IR をファイルに書く(形式は拡張子 .wopt / .wopt.json で決まる)。"""
        self.build().write(path)

    @staticmethod
    def read(path: str) -> _core.IrModel:
        """IR をファイルから読む。"""
        return _core.IrModel.read(path)


def _per_element(value: float | Sequence[float], size: int) -> list[float]:
    """全要素に共通の数か、要素ごとの値を、長さ `size` の列にする。"""
    values, shape = to_array(value)
    if not shape:
        return values * size
    if len(values) != size:
        raise _core.BuildError(f"上下限の数 {len(values)} が変数の数 {size} と合いません")
    return values
