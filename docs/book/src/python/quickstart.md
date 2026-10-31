# Python API ガイド

Python からは、定式化(Formulation)を書いて `wingopt.solve` に渡します。式の構築・求解・検証は Rust 側が行い、Python 側は定式化の組み立てと Log 変換だけを担当します。

## クイックスタート

```python
from dataclasses import dataclass
import wingopt
from wingopt import Formulation, Model, constraint, objective_term

@dataclass(frozen=True)
class Plan:
    profit: list[float]
    hours: list[float]
    capacity: float

class ProductionPlan(Formulation[Plan, list[float]]):
    sense = "maximize"

    def set_variables(self, model: Model, data: Plan) -> None:
        self.x = model.add_vars("x", len(data.profit))

    @constraint("capacity")
    def capacity(self, model: Model, data: Plan) -> None:
        model.add_linear(model.linear(self.x, data.hours), upper=data.capacity)

    @objective_term("profit")
    def profit(self, model: Model, data: Plan) -> wingopt.LinearExpr:
        return model.linear(self.x, data.profit)

    def get_sol(self, values: list[float], data: Plan) -> list[float]:
        return [values[v] for v in self.x]

log = wingopt.solve(ProductionPlan(), Plan([3.0, 2.0], [1.0, 2.0], 8.0))
print(log.status, log.output)  # Status.OPTIMAL [8.0, 0.0]
```

開発環境では `just py-dev` でネイティブ拡張をインストールしてから使います。

## 求解の流れ

```mermaid
sequenceDiagram
    participant U as 利用者
    participant S as solve.py
    participant F as Formulation
    participant N as _core(Rust)
    U->>S: solve(定式化, データ, バックエンド, Config)
    S->>S: Config の名前とパラメータを検証
    S->>F: build(データ, Config)
    F-->>S: Model → IR
    S->>N: solve(IR)
    N->>N: Capability 照合 → 求解 → 検証
    N-->>S: 結果(JSON)
    S->>S: Log 変換(3 段)
    S->>F: get_sol(解の値, データ)
    S-->>U: Log
```

この図の読み方:設定の誤りは IR を作る前に、エンジンの非対応は求解の前にエラーになります。解が見つかったときだけ `get_sol` が呼ばれます。
