"""求解結果の型:Status、Termination、LevelResult、Violation、Event、RunInfo、Log。

ネイティブの JSON から作るのは refine.py の 1 段目(バックエンド共通の変換)。
用語は docs/glossary.md に従う。関連:refine.py、solve.py。
"""

from __future__ import annotations

import enum
from dataclasses import dataclass, field
from typing import Any, Generic, TypeVar

Out = TypeVar("Out")


class Status(enum.Enum):
    """求解の結論(何が分かったか)。"""

    OPTIMAL = "optimal"
    FEASIBLE = "feasible"
    INFEASIBLE = "infeasible"
    UNBOUNDED = "unbounded"
    INFEASIBLE_OR_UNBOUNDED = "infeasible_or_unbounded"
    NOT_FOUND = "not_found"
    ERROR = "error"


class Termination(enum.Enum):
    """終了理由(なぜ止まったか)。"""

    COMPLETED = "completed"
    TIME_LIMIT = "time_limit"
    INTERRUPTED = "interrupted"
    SOLUTION_LIMIT = "solution_limit"
    ITERATION_LIMIT = "iteration_limit"
    FAILED = "failed"


@dataclass(frozen=True)
class LevelResult:
    """辞書式目的の 1 レベルの結果。分からない値は None。"""

    value: float | None
    bound: float | None

    @property
    def gap(self) -> float | None:
        """Gap = |value − bound| / |value|(value == bound なら 0、定義できなければ None)。"""
        if self.value is None or self.bound is None:
            return None
        diff = abs(self.value - self.bound)
        if diff == 0.0:
            return 0.0
        return None if self.value == 0.0 else diff / abs(self.value)


@dataclass(frozen=True)
class Violation:
    """検証器が見つけた違反 1 件。"""

    kind: str  # "lower_bound" | "upper_bound" | "integrality" | "constraint"
    target: int  # 変数 ID、または制約の種類の表の中の添字
    constraint_kind: str | None  # 制約の種類("linear" など)。変数の違反では None
    group: str | None  # 制約グループ名(変数の違反では None)
    group_active: bool
    amount: float


@dataclass(frozen=True)
class Event:
    """求解中の出来事 1 件。"""

    kind: str  # "incumbent" | "bound_update" | "phase"
    elapsed_secs: float
    work: int
    detail: dict[str, Any] = field(default_factory=dict)


@dataclass(frozen=True)
class RunInfo:
    """実行情報。検証にかかった時間を必ず含む。"""

    solver_id: str
    solve_secs: float
    verify_mode: str
    verify_secs: float
    verified_solutions: int
    invalid_solutions: int
    # 実際に使ったパラメータ(ID → 値の表示)。auto はエンジンが選んだものに置き換わる
    params: dict[str, str] = field(default_factory=dict)


@dataclass
class Log(Generic[Out]):
    """1 回の求解の記録。violations が None なら未検証(verify="off"、または解が無い)。"""

    status: Status
    termination: Termination
    reason: str | None
    values: list[float] | None
    levels: list[LevelResult]
    violations: list[Violation] | None
    events: list[Event]
    run_info: RunInfo
    output: Out | None = None
