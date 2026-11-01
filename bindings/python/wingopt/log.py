"""求解結果の型(Status・Termination・LevelResult・Violation・Event・RunInfo・Log)と Log 変換。

Log 変換は 3 段:1 段目はバックエンド共通(ネイティブの JSON → Log)、2 段目は定式化の後処理
(Formulation.refine_log)、3 段目は @log_refiner(定式化クラスの継承をたどって、最も近いクラスに
登録されたものを使う)。用語は docs/glossary.md に従う。関連:solve.py、formulation.py。
"""

from __future__ import annotations

import enum
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import TYPE_CHECKING, Any, Generic, TypeVar

if TYPE_CHECKING:
    # 型の注釈だけに使う(formulation.py がこのファイルを取り込むため、実行時に取り込むと循環する)
    from wingopt.formulation import Formulation

Out = TypeVar("Out")


class Status(enum.Enum):
    """求解の結論(何が分かったか)。"""

    OPTIMAL = "optimal"
    # 最適だが、解が上下限か制約を丸め誤差程度破る(違反の量は Log.reason)
    OPTIMAL_INEXACT = "optimal_inexact"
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
    nodes: int | None = None  # 探索木のノード数(MIP など、ノードを数えるエンジンだけ)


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
    work: int = 0  # エンジン固有の作業量カウンタの最終値(LP の反復回数など)
    nodes: int | None = None  # 探索木のノード数(MIP など、ノードを数えるエンジンだけ)


Refiner = Callable[[Log[Any], Any], Log[Any]]
R = TypeVar("R", bound=Refiner)

_REFINERS: dict[tuple[type[Any], str], Refiner] = {}


def log_refiner(formulation: type[Formulation[Any, Any]], backend: str) -> Callable[[R], R]:
    """定式化クラスとバックエンド ID の組に、Log 変換の 3 段目を登録する。

    関数は (log, data) を受け取り、変換後の Log を返す。
    """

    def register(fn: R) -> R:
        _REFINERS[(formulation, backend)] = fn
        return fn

    return register


def find_refiner(formulation: type[Any], backend: str) -> Refiner | None:
    """定式化クラスの継承(MRO)をたどり、最初に見つかった @log_refiner を返す。"""
    for klass in formulation.__mro__:
        fn = _REFINERS.get((klass, backend))
        if fn is not None:
            return fn
    return None


def refine(
    raw: dict[str, Any],
    formulation: Formulation[Any, Any],
    data: Any,
    backend: str,
    group_names: list[str],
) -> Log[Any]:
    """3 段の変換を順に行う。group_names は違反のグループ ID を名前に直すために使う。"""
    log = from_native(raw, group_names)
    log = formulation.refine_log(log, data)
    custom = find_refiner(type(formulation), backend)
    return custom(log, data) if custom is not None else log


def from_native(raw: dict[str, Any], group_names: list[str]) -> Log[Any]:
    """1 段目:ネイティブの結果(CLI の wingopt solve と同じ JSON)を Log にする。"""
    solution = raw.get("solution")
    violations = raw.get("violations")
    return Log(
        status=Status(raw["status"]),
        termination=Termination(raw["termination"]),
        reason=raw.get("reason"),
        values=None if solution is None else list(solution["values"]),
        levels=[LevelResult(lv.get("value"), lv.get("bound")) for lv in raw.get("levels", [])],
        violations=None
        if violations is None
        else [violation_from_native(v, group_names) for v in violations],
        events=[_event(e) for e in raw.get("events", [])],
        run_info=RunInfo(**raw["run_info"]),
        work=int(raw.get("work", 0)),
        nodes=raw.get("nodes"),
    )


def violation_from_native(raw: dict[str, Any], group_names: list[str]) -> Violation:
    kind = raw["kind"]
    constraint = kind.get("constraint")
    target = kind["var"] if constraint is None else constraint["index"]
    group = raw.get("group")
    return Violation(
        kind=kind["type"],
        target=int(target),
        constraint_kind=None if constraint is None else str(constraint["kind"]),
        group=None if group is None else group_names[group],
        group_active=bool(raw["group_active"]),
        amount=float(raw["amount"]),
    )


def _event(raw: dict[str, Any]) -> Event:
    detail = {k: v for k, v in raw["kind"].items() if k != "type"}
    return Event(raw["kind"]["type"], raw["elapsed_secs"], raw["work"], detail, raw.get("nodes"))
