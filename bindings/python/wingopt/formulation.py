"""定式化の基底 Formulation と、登録用デコレータ @constraint・@objective_term。

build は Template Method で、set_variables → @constraint(グループごと)→ @objective_term →
辞書式レベル → 制約グループの有効・無効、の順に Model を組み立てる。関連:model.py、config.py。
"""

from __future__ import annotations

from abc import ABC, abstractmethod
from collections.abc import Callable
from typing import Any, ClassVar, Generic, TypeVar

from wingopt import _core
from wingopt.config import Config
from wingopt.expr import Expr
from wingopt.log import Log
from wingopt.model import Model

In = TypeVar("In")
Out = TypeVar("Out")
F = TypeVar("F", bound=Callable[..., Any])

_CONSTRAINT_ATTR = "_wingopt_constraint"
_TERM_ATTR = "_wingopt_objective_term"


def constraint(name: str) -> Callable[[F], F]:
    """メソッドを制約グループ `name` として登録する。メソッドは (self, model, data) を受け取り、
    model.add_constraint(...) で制約を追加する(グループ名は省略できる)。
    """

    def mark(method: F) -> F:
        setattr(method, _CONSTRAINT_ATTR, name)
        return method

    return mark


def objective_term(name: str) -> Callable[[F], F]:
    """メソッドを目的項 `name` として登録する。メソッドはスカラーの式(Expr)か線形式を返す。"""

    def mark(method: F) -> F:
        setattr(method, _TERM_ATTR, name)
        return method

    return mark


class Formulation(ABC, Generic[In, Out]):
    """定式化:入力データ In からモデルを作り、解から出力 Out を作る。

    サブクラスは set_variables と get_sol を実装し、制約と目的項をデコレータで登録する。
    """

    #: 最適化の向き("minimize" / "maximize")
    sense: ClassVar[str] = "minimize"

    @abstractmethod
    def set_variables(self, model: Model, data: In) -> None:
        """変数を追加する(変数 ID は self に保存して制約・目的項で使う)。"""

    @abstractmethod
    def get_sol(self, values: list[float], data: In) -> Out:
        """解の値(変数 ID の添字順)から出力を作る。"""

    def refine_log(self, log: Log[Out], data: In) -> Log[Out]:
        """Log 変換の 2 段目(定式化の後処理)。既定では何もしない。"""
        return log

    @classmethod
    def constraint_names(cls) -> list[str]:
        """登録された制約グループ名(定義順)。"""
        return [name for name, _ in cls._registered(_CONSTRAINT_ATTR)]

    @classmethod
    def term_names(cls) -> list[str]:
        """登録された目的項名(定義順)。"""
        return [name for name, _ in cls._registered(_TERM_ATTR)]

    @classmethod
    def _registered(cls, attr: str) -> list[tuple[str, Callable[..., Any]]]:
        found: dict[str, Callable[..., Any]] = {}
        for klass in reversed(cls.__mro__):
            for member in vars(klass).values():
                name = getattr(member, attr, None)
                if isinstance(name, str):
                    found[name] = member
        return list(found.items())

    def build(self, data: In, config: Config) -> Model:
        """Template Method:モデルを組み立てる(サブクラスで上書きしない)。"""
        model = Model()
        model.set_sense(self.sense)
        self.set_variables(model, data)
        for name, method in self._registered(_CONSTRAINT_ATTR):
            with model.group(name):
                method(self, model, data)
        for name, method in self._registered(_TERM_ATTR):
            expr = method(self, model, data)
            if not isinstance(expr, (_core.LinearExpr, Expr)):
                raise _core.BuildError(f"@objective_term {name} は線形式を返してください")
            model.add_term(name, expr)
        levels = config.objectives
        if levels is None:
            # 既定:全目的項を重み 1 で足した 1 レベル(目的項が無ければ実行可能解を求めるだけ)
            levels = [dict.fromkeys(self.term_names(), 1.0)] if self.term_names() else []
        for level in levels:
            model.add_level(level)
        for group, active in config.constraints.items():
            model.set_group_active(group, active)
        return model
