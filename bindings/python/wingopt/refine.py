"""Log 変換(refine)の 3 段パイプラインと、利用者が登録する @log_refiner。

1 段目:バックエンド共通(ネイティブの JSON → Log)。2 段目:定式化の後処理(Formulation.refine_log)。
3 段目:@log_refiner(定式化クラスの継承をたどって、最も近いクラスに登録されたものを使う)。
関連:log.py、formulation.py、solve.py。
"""

from __future__ import annotations

from collections.abc import Callable
from typing import Any, TypeVar

from wingopt.formulation import Formulation
from wingopt.log import Event, LevelResult, Log, RunInfo, Status, Termination, Violation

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
    return Event(raw["kind"]["type"], raw["elapsed_secs"], raw["work"], detail)
