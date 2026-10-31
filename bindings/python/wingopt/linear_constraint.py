"""制約 Constraint と、連鎖比較(`lo <= x <= hi`、`x <= y <= z <= 10`)をつなぐ仕組み。

Python は `a <= b <= c` を `(a <= b) and (b <= c)` と評価し、途中で左の結果の `__bool__` を
呼ぶ。そこで `__bool__` は制約を「つなぎ待ち」として預かって True を返し、次の比較が真ん中の項
(同じオブジェクト)を共有していればつないで 1 つの制約にする。共有していなければ、制約を
if・and・or などで真偽値として使ったとみなしてエラーにする。
関連:expr.py(比較演算子)、model.py(add_constraint)。
"""

from __future__ import annotations

import threading
from dataclasses import dataclass, field
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from wingopt.expr import Expr

_MISUSE = (
    "制約を真偽値として使えません(if・and・or・not など)。連鎖比較 a <= x <= b はそのまま書けます"
)

# つなぎ待ちの制約(スレッドごと)
_chain = threading.local()


@dataclass(frozen=True)
class Part:
    """制約の 1 つの塊:`lower <= expr <= upper`(要素ごと)。式の定数項は追加時に上下限へ移る。"""

    expr: Expr
    lower: list[float]
    upper: list[float]


@dataclass(frozen=True)
class Constraint:
    """制約。1 つ以上の塊からなる(連鎖比較 `x <= y <= z` は 2 つの塊)。"""

    parts: tuple[Part, ...]
    # 連鎖をつなぐ判定に使う、最後の比較の両辺(同じオブジェクトかどうかだけを見る)
    operands: tuple[object, ...] = field(default=(), compare=False, repr=False)

    @staticmethod
    def link(part: Part, operands: tuple[object, ...]) -> Constraint:
        """比較 1 つ分の制約を作り、つなぎ待ちの制約があれば連鎖としてつなぐ。"""
        new = Constraint((part,), operands)
        pending = take_pending()
        if pending is None:
            return new
        if not any(a is b for a in pending.operands for b in operands):
            raise TypeError(_MISUSE)
        return pending.joined(new)

    def joined(self, other: Constraint) -> Constraint:
        """2 つの制約を両方満たす制約。同じ式の塊は上下限を重ねて 1 つにする。

        `0 <= x <= 1` は範囲制約 1 本になる。
        """
        parts = list(self.parts)
        for part in other.parts:
            same = next((i for i, p in enumerate(parts) if p.expr is part.expr), None)
            if same is None:
                parts.append(part)
                continue
            p = parts[same]
            lower = [max(a, b) for a, b in zip(p.lower, part.lower, strict=True)]
            upper = [min(a, b) for a, b in zip(p.upper, part.upper, strict=True)]
            parts[same] = Part(p.expr, lower, upper)
        return Constraint(tuple(parts), other.operands)

    def __bool__(self) -> bool:
        # 連鎖比較の途中でだけ呼ばれる想定。預かった制約は次の比較がつなぐ
        if take_pending() is not None:
            raise TypeError(_MISUSE)
        _chain.pending = self
        return True


def take_pending() -> Constraint | None:
    """つなぎ待ちの制約を取り出す(無ければ None)。"""
    pending: Constraint | None = getattr(_chain, "pending", None)
    _chain.pending = None
    return pending


def ensure_no_pending() -> None:
    """つなぎ待ちの制約が残っていれば、真偽値として使われたのでエラーにする。"""
    if take_pending() is not None:
        raise TypeError(_MISUSE)
