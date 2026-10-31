"""求解の設定 Config。値の範囲と名前を求解前に検証する。

制約グループ名・目的項名は定式化と照合し(validate_names)、パラメータはエンジンの
レジストリで検証する(backend.py)。関連:formulation.py、solve.py。
"""

from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from dataclasses import dataclass, field

from wingopt._core import ConfigError

ParamValue = bool | int | float | str
VERIFY_MODES = ("off", "final", "all")


@dataclass(frozen=True)
class Config:
    """求解の設定。

    >>> Config(verify="all", constraints={"capacity": False}).verify
    'all'
    """

    threads: int = 1
    time_limit: float | None = None
    seed: int = 0
    # 制約グループ名 → 有効(True)/ 無効(False)。指定しないグループは有効
    constraints: Mapping[str, bool] = field(default_factory=dict)
    # 辞書式目的のレベルの並び(各レベルは 目的項名 → 重み)。None なら定式化の既定
    objectives: Sequence[Mapping[str, float]] | None = None
    params: Mapping[str, ParamValue] = field(default_factory=dict)
    verify: str = "final"

    def __post_init__(self) -> None:
        if self.verify not in VERIFY_MODES:
            raise ConfigError(f"verify は off / final / all のいずれかです: {self.verify!r}")
        if self.threads < 1:
            raise ConfigError(f"threads は 1 以上です: {self.threads}")
        if self.time_limit is not None and self.time_limit <= 0:
            raise ConfigError(f"time_limit は正の秒数です: {self.time_limit}")
        if self.objectives is not None and any(len(level) == 0 for level in self.objectives):
            raise ConfigError("objectives の各レベルには目的項が 1 つ以上必要です")

    def validate_names(self, constraint_names: Iterable[str], term_names: Iterable[str]) -> None:
        """定式化に登録されていない制約グループ名・目的項名があれば ConfigError を送出する。"""
        _check_known("制約グループ", self.constraints, set(constraint_names))
        known_terms = set(term_names)
        for level in self.objectives or []:
            _check_known("目的項", level, known_terms)


def _check_known(what: str, names: Iterable[str], known: set[str]) -> None:
    unknown = sorted(set(names) - known)
    if unknown:
        raise ConfigError(f"未登録の{what}名: {', '.join(unknown)}(登録済み: {sorted(known)})")
