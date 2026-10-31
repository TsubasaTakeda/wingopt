"""Python 側のモデル Model。ネイティブの ModelBuilder を包み、式の構築は Rust に任せる。

制約は「現在の制約グループ」に追加する(グループは Formulation.build が切り替える)。
write / read で .wopt / .wopt.json を読み書きする。関連:_core.pyi、formulation.py。
"""

from __future__ import annotations

import math
from collections.abc import Iterator, Mapping, Sequence
from contextlib import contextmanager

from wingopt import _core

VarKind = str  # "continuous" | "integer" | "binary"


class Model:
    """モデルの組み立て役。

    >>> m = Model()
    >>> x = m.add_vars("x", 2, ub=1.0)
    >>> with m.group("cap"):
    ...     _ = m.add_linear(m.linear(x, [1.0, 1.0]), upper=1.0)
    >>> m.build().num_constraints
    1
    """

    def __init__(self) -> None:
        self._builder = _core.ModelBuilder()
        self._group: int | None = None
        self._built: _core.IrModel | None = None

    def add_var(
        self, name: str, kind: VarKind = "continuous", lb: float = 0.0, ub: float = math.inf
    ) -> int:
        """変数を 1 つ追加し、変数 ID を返す。"""
        return self._builder.add_var(name, kind, lb, ub)

    def add_vars(
        self,
        prefix: str,
        count: int,
        kind: VarKind = "continuous",
        lb: float = 0.0,
        ub: float = math.inf,
    ) -> list[int]:
        """`prefix[0]`〜`prefix[count-1]` の変数を追加し、変数 ID の列を返す。"""
        return [self.add_var(f"{prefix}[{i}]", kind, lb, ub) for i in range(count)]

    def linear(
        self, vars: Sequence[int], coefs: Sequence[float], constant: float = 0.0
    ) -> _core.LinearExpr:
        """線形式 `Σ coefs[i]·x[vars[i]] + constant` を作る(Rust 側で保持する)。"""
        return _core.LinearExpr(vars, coefs, constant)

    def add_linear(
        self, expr: _core.LinearExpr, lower: float = -math.inf, upper: float = math.inf
    ) -> int:
        """現在の制約グループに `lower <= expr <= upper` を追加し、制約 ID を返す。"""
        if self._group is None:
            raise _core.BuildError("制約は @constraint のメソッドの中で追加してください")
        return self._builder.add_linear(self._group, expr, lower, upper)

    @contextmanager
    def group(self, name: str) -> Iterator[None]:
        """この中で追加した制約を、制約グループ `name` に入れる。"""
        self._group = self._builder.add_group(name)
        try:
            yield
        finally:
            self._group = None

    def add_term(self, name: str, expr: _core.LinearExpr) -> int:
        """目的項を登録する。"""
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
