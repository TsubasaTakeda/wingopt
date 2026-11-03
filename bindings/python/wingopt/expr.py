"""線形式の配列 Expr。演算子と .T・.sum()・[...] で式を組み立て、比較で制約を作る。

演算子は + - * / @ <= >= ==(連鎖比較 `0 <= x <= y <= 5` も書ける)。計算は Rust 側の
_core.ExprArray が行い、Python 側では項ごとのオブジェクトを作らない。numpy の配列とも
組み合わせられる(numpy には依存しない。数・入れ子のリスト・tolist() を持つ配列を受け付ける)。
関連:linear_constraint.py、model.py(add_vars・add_constraint)、_core.pyi。
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from itertools import product
from typing import TYPE_CHECKING, Any

from wingopt import _core
from wingopt.linear_constraint import Constraint, Part

if TYPE_CHECKING:
    from wingopt.global_constraints import Not

Number = int | float


def to_array(obj: Any) -> tuple[list[float], list[int]]:
    """数・入れ子のリスト・tolist() を持つ配列を (行優先の値, 形) にする。"""
    if hasattr(obj, "tolist"):
        obj = obj.tolist()
    if isinstance(obj, (int, float)):
        return [float(obj)], []
    if not isinstance(obj, Sequence) or isinstance(obj, str):
        raise TypeError(f"数・リスト・配列のいずれかが必要です: {type(obj).__name__}")
    items = list(obj)
    if all(isinstance(v, (int, float)) for v in items):
        return [float(v) for v in items], [len(items)]
    rows = [list(r.tolist() if hasattr(r, "tolist") else r) for r in items]
    width = len(rows[0]) if rows else 0
    if any(len(r) != width for r in rows):
        raise ValueError("行列の行の長さが揃っていません")
    return [float(v) for r in rows for v in r], [len(rows), width]


def _size(shape: Sequence[int]) -> int:
    return math.prod(shape)


class Expr:
    """線形式の配列(スカラー・ベクトル・行列)。

    >>> import wingopt
    >>> m = wingopt.Model()
    >>> x = m.add_vars("x", 3)
    >>> (2 * x + 1).shape
    (3,)
    >>> ([1.0, 2.0, 3.0] @ x).shape
    ()
    """

    # numpy の演算子に任せず、こちらの逆演算(__radd__・__rmatmul__ など)を呼ばせる
    __array_ufunc__ = None

    def __init__(self, core: _core.ExprArray) -> None:
        self._core = core

    @staticmethod
    def constant(value: Any) -> Expr:
        """定数(数・リスト・配列)を式にする。"""
        values, shape = to_array(value)
        return Expr(_core.ExprArray.constant(values, shape))

    @property
    def core(self) -> _core.ExprArray:
        """ネイティブの式の配列。"""
        return self._core

    @property
    def shape(self) -> tuple[int, ...]:
        """形(スカラーは ())。"""
        return tuple(self._core.shape)

    @property
    def size(self) -> int:
        """要素の数。"""
        return _size(self.shape)

    @property
    def T(self) -> Expr:
        """転置。"""
        return Expr(self._core.transpose())

    def sum(self) -> Expr:
        """全要素の和(スカラー)。"""
        return Expr(self._core.sum())

    def value(self, values: Sequence[float]) -> Any:
        """解の値(変数 ID の添字順)を代入した値。

        形に合わせて、スカラー・リスト・入れ子のリストで返す。
        """
        flat = self._core.evaluate(list(values))
        if not self.shape:
            return flat[0]
        if len(self.shape) == 1:
            return flat
        width = self.shape[1]
        return [flat[i : i + width] for i in range(0, len(flat), width)]

    def __len__(self) -> int:
        return len(self._core)

    def __getitem__(self, key: Any) -> Expr:
        keys = key if isinstance(key, tuple) else (key,)
        if len(keys) > len(self.shape):
            raise IndexError(f"添字が多すぎます(形 {self.shape})")
        keys = keys + (slice(None),) * (len(self.shape) - len(keys))
        axes: list[range] = []
        new_shape: list[int] = []
        for k, dim in zip(keys, self.shape, strict=True):
            if isinstance(k, slice):
                axes.append(range(*k.indices(dim)))
                new_shape.append(len(axes[-1]))
            else:
                i = int(k) + dim if int(k) < 0 else int(k)
                if not 0 <= i < dim:
                    raise IndexError(f"添字 {k} は範囲外です(長さ {dim})")
                axes.append(range(i, i + 1))
        strides = [_size(self.shape[d + 1 :]) for d in range(len(self.shape))]
        flat = [sum(i * s for i, s in zip(idx, strides, strict=True)) for idx in product(*axes)]
        return Expr(self._core.select(flat, new_shape))

    def _lift(self, other: Any) -> Expr:
        return other if isinstance(other, Expr) else Expr.constant(other)

    def __add__(self, other: Any) -> Expr:
        return Expr(self._core.add(self._lift(other)._core))

    def __radd__(self, other: Any) -> Expr:
        return self.__add__(other)

    def __sub__(self, other: Any) -> Expr:
        return self + (-self._lift(other))

    def __rsub__(self, other: Any) -> Expr:
        return self._lift(other) + (-self)

    def __invert__(self) -> Not:
        """0-1 変数の否定のリテラル(節・指示制約・区間の存在に使う)。"""
        from wingopt.global_constraints import Not

        return Not(self)

    def __neg__(self) -> Expr:
        return Expr(self._core.scale([-1.0]))

    def __pos__(self) -> Expr:
        return self

    def __mul__(self, other: Any) -> Expr:
        if isinstance(other, Expr):
            raise TypeError("式どうしの積は線形ではありません")
        values, shape = to_array(other)
        if shape and tuple(shape) != self.shape:
            raise ValueError(f"要素ごとの積の形が合いません: {self.shape} * {tuple(shape)}")
        return Expr(self._core.scale(values))

    def __rmul__(self, other: Any) -> Expr:
        return self.__mul__(other)

    def __truediv__(self, other: Number) -> Expr:
        return Expr(self._core.scale([1.0 / float(other)]))

    def __matmul__(self, other: Any) -> Expr:
        if isinstance(other, Expr):
            raise TypeError("式どうしの積は線形ではありません")
        values, shape = to_array(other)
        rows, cols = (shape[0], 1) if len(shape) == 1 else (shape[0], shape[1])
        result = Expr(self._core.matmul_right(values, rows, cols))
        # 右がベクトルなら、結果の最後の軸を落とす(numpy と同じ)
        return result._drop_axis(-1) if len(shape) == 1 else result

    def __rmatmul__(self, other: Any) -> Expr:
        values, shape = to_array(other)
        rows, cols = (1, shape[0]) if len(shape) == 1 else (shape[0], shape[1])
        result = Expr(self._core.matmul_left(values, rows, cols))
        # 左がベクトルなら、結果の最初の軸を落とす(numpy と同じ)
        return result._drop_axis(0) if len(shape) == 1 else result

    def _drop_axis(self, axis: int) -> Expr:
        shape = list(self.shape)
        if shape and shape[axis] == 1:
            del shape[axis]
        return Expr(self._core.select(list(range(self.size)), shape))

    def _compare(self, other: Any, lower: float, upper: float) -> Constraint:
        """比較 `lower <= self - other <= upper` の制約。連鎖比較ならつなぎ待ちの制約とつなぐ。"""
        part: Part | None = None
        if not isinstance(other, Expr):
            values, shape = to_array(other)
            if not shape or tuple(shape) == self.shape:
                # 定数との比較は定数を上下限へ移す(同じ式を挟む連鎖を範囲制約 1 本にするため)
                values = values * self.size if not shape else values
                part = Part(self, [lower + v for v in values], [upper + v for v in values])
        if part is None:
            diff = self - other
            part = Part(diff, [lower] * diff.size, [upper] * diff.size)
        return Constraint.link(part, (self, other))

    def __le__(self, other: Any) -> Constraint:
        return self._compare(other, -math.inf, 0.0)

    def __ge__(self, other: Any) -> Constraint:
        return self._compare(other, 0.0, math.inf)

    # 演算子で制約を作るため、object.__eq__(-> bool)と違う型を返す(numpy と同じ扱い)
    def __eq__(self, other: Any) -> Constraint:  # type: ignore[override]
        return self._compare(other, 0.0, 0.0)

    __hash__ = None  # type: ignore[assignment]  # __eq__ を上書きしたので辞書のキーにはできない

    def between(self, lower: Any, upper: Any) -> Constraint:
        """範囲制約 `lower <= self <= upper`(連鎖比較 `lower <= self <= upper` と同じ)。"""
        lo, lo_shape = to_array(lower)
        up, up_shape = to_array(upper)
        n = self.size
        lo = lo * n if not lo_shape else lo
        up = up * n if not up_shape else up
        if len(lo) != n or len(up) != n:
            raise ValueError("上下限の形が式と合いません")
        return Constraint((Part(self, lo, up),), (self,))

    def __repr__(self) -> str:
        return f"Expr(shape={self.shape})"
