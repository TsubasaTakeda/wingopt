"""線形以外の制約(大域制約・論理制約・スケジューリング)を足すメソッド GlobalConstraintsMixin。

式は Expr(配列なら要素ごと)かスカラーの Expr の列で渡す。1 つの変数でない式は、
Rust 側が補助の整数変数を作って線形の等式で結ぶ。
リテラルは 0-1 変数か、その否定 `~x`(Not)。区間は Interval。
関連:model.py(Model がこれを継承する)、expr.py(`~x`)、_core.pyi(ModelBuilder の add_* )。
"""

from __future__ import annotations

from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from typing import Any

from wingopt import _core
from wingopt.expr import Expr
from wingopt.linear_constraint import Constraint, ensure_no_pending


@dataclass(frozen=True)
class Not:
    """0-1 変数の否定のリテラル(`~x`)。`x = 0` のとき真。"""

    expr: Expr


# リテラル:0-1 変数の式か、その否定
LiteralLike = Expr | Not


@dataclass(frozen=True)
class Interval:
    """区間 `[start, start + size)`。`presence` が偽なら制約から外れる(add_interval が作る)。"""

    id: int
    start: Expr
    size: int
    presence: LiteralLike | None

    @property
    def end(self) -> Expr:
        """終了の時刻 `start + size` の式。"""
        return self.start + self.size


class GlobalConstraintsMixin:
    """Model に、線形以外の制約を足すメソッドを加える。グループの選び方は add_constraint と同じ。"""

    _builder: _core.ModelBuilder

    def _resolve_group(self, group: str | None) -> int:
        raise NotImplementedError  # Model が実装する

    def add_all_different(self, exprs: Expr | Sequence[Expr], group: str | None = None) -> int:
        """式の値が全て異なる(all_different)。式は整数の変数で書く。"""
        return self._builder.add_all_different(self._resolve_group(group), _scalars(exprs))

    def add_element(
        self, index: Expr, array: Expr | Sequence[Expr | float], group: str | None = None
    ) -> Expr:
        """`array[index]`(添字は 0 始まり)を値に取る変数を作って返す(element)。

        配列が全て数なら table に直す。
        """
        g = self._resolve_group(group)
        if not isinstance(array, Expr) and all(isinstance(v, (int, float)) for v in array):
            values = [float(v) for v in array]  # type: ignore[arg-type]
            var = self._builder.add_element_constants(g, _scalar(index), values)
        else:
            var = self._builder.add_element(g, _scalar(index), _scalars(array))
        return Expr(_core.ExprArray.from_vars([var], []))

    def add_table(
        self,
        exprs: Expr | Sequence[Expr],
        tuples: Iterable[Sequence[float]],
        group: str | None = None,
    ) -> int:
        """式の値の組が `tuples` のどれかに一致する(table)。"""
        rows = [[float(v) for v in t] for t in tuples]
        return self._builder.add_table(self._resolve_group(group), _scalars(exprs), rows)

    def add_clause(self, literals: Sequence[LiteralLike], group: str | None = None) -> int:
        """リテラルのどれか 1 つ以上が真(節)。リテラルは 0-1 変数か `~x`。"""
        return self._builder.add_clause(
            self._resolve_group(group), [_literal(lit) for lit in literals]
        )

    def add_indicator(
        self, literal: LiteralLike, constraint: Constraint, group: str | None = None
    ) -> list[int]:
        """「`literal` が真なら `constraint`(線形の比較。配列なら要素ごと)」(指示制約)。"""
        ensure_no_pending()
        g = self._resolve_group(group)
        lit = _literal(literal)
        rows: list[int] = []
        for part in constraint.parts:
            for i in range(part.expr.size):
                expr = part.expr.core.element(i)
                rows.append(self._builder.add_indicator(g, lit, expr, part.lower[i], part.upper[i]))
        return rows

    def add_interval(
        self,
        start: Expr,
        size: int,
        presence: LiteralLike | None = None,
        group: str | None = None,
    ) -> Interval:
        """区間 `[start, start + size)` を作る。`presence` が偽なら区間は制約から外れる。

        開始の式が 1 つの変数でなければ、補助の変数をグループの等式で結ぶ。
        """
        g = self._resolve_group(group)
        lit = None if presence is None else _literal(presence)
        k = self._builder.add_interval(g, _scalar(start), float(size), lit)
        return Interval(k, start, size, presence)

    def add_no_overlap(self, intervals: Sequence[Interval], group: str | None = None) -> int:
        """区間どうしが重ならない(no_overlap)。"""
        return self._builder.add_no_overlap(self._resolve_group(group), [iv.id for iv in intervals])

    def add_cumulative(
        self,
        intervals: Sequence[Interval],
        demands: Sequence[float],
        capacity: float,
        group: str | None = None,
    ) -> int:
        """各時刻で、区間の需要の和が `capacity` 以下(cumulative)。"""
        if len(intervals) != len(demands):
            raise _core.BuildError("区間の数と需要の数が合いません")
        tasks = [(iv.id, float(d)) for iv, d in zip(intervals, demands, strict=True)]
        return self._builder.add_cumulative(self._resolve_group(group), tasks, float(capacity))


def _scalar(expr: Any) -> _core.LinearExpr:
    """スカラーの式(か数)を 1 本の線形式にする。"""
    if isinstance(expr, Expr):
        if expr.size != 1:
            raise _core.BuildError(f"スカラーの式が必要です(形 {expr.shape})")
        return expr.core.element(0)
    if isinstance(expr, (int, float)):
        return _core.LinearExpr([], [], float(expr))
    raise TypeError(f"式か数が必要です: {type(expr).__name__}")


def _scalars(exprs: Any) -> list[_core.LinearExpr]:
    """配列の式(要素ごと)か、スカラーの式の列を、線形式の列にする。"""
    if isinstance(exprs, Expr):
        return [exprs.core.element(i) for i in range(exprs.size)]
    return [_scalar(e) for e in exprs]


def _literal(lit: Any) -> tuple[_core.LinearExpr, bool]:
    """リテラル(0-1 変数の式か Not)を (線形式, 否定するか) にする。"""
    if isinstance(lit, Not):
        return _scalar(lit.expr), True
    return _scalar(lit), False
