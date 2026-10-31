"""テスト用の toy 問題:生産計画 LP の定式化(入出力 dataclass 付き)。

製品ごとの生産量 x[i] を、作業時間の上限と需要の上限のもとで利益最大化する。
関連:test_model.py、test_solve.py。
"""

from __future__ import annotations

from dataclasses import dataclass

from wingopt import Formulation, LinearExpr, Model, constraint, objective_term


@dataclass(frozen=True)
class PlanInput:
    """生産計画の入力。"""

    products: list[str]
    profit: list[float]
    hours: list[float]
    demand: list[float]
    capacity: float


@dataclass(frozen=True)
class PlanOutput:
    """生産計画の出力(製品名 → 生産量)。"""

    units: dict[str, float]


class ProductionPlan(Formulation[PlanInput, PlanOutput]):
    """利益最大化の生産計画。"""

    sense = "maximize"

    def set_variables(self, model: Model, data: PlanInput) -> None:
        self.x = model.add_vars("x", len(data.products))

    @constraint("capacity")
    def capacity(self, model: Model, data: PlanInput) -> None:
        model.add_linear(model.linear(self.x, data.hours), upper=data.capacity)

    @constraint("demand")
    def demand(self, model: Model, data: PlanInput) -> None:
        for var, limit in zip(self.x, data.demand, strict=True):
            model.add_linear(model.linear([var], [1.0]), upper=limit)

    @objective_term("profit")
    def profit(self, model: Model, data: PlanInput) -> LinearExpr:
        return model.linear(self.x, data.profit)

    def get_sol(self, values: list[float], data: PlanInput) -> PlanOutput:
        return PlanOutput({p: values[v] for p, v in zip(data.products, self.x, strict=True)})


def sample_input() -> PlanInput:
    """手計算できる小さな入力。"""
    return PlanInput(
        products=["a", "b"],
        profit=[3.0, 2.0],
        hours=[1.0, 2.0],
        demand=[4.0, 3.0],
        capacity=8.0,
    )
