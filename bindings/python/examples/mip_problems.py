"""just mip-compare で解く、意味の分かる MIP の例題(ナップサック・施設配置・固定費付き生産計画)。

データはシード付きで生成し、どれも実行可能で有界になるようにする。大きさ m × n の意味は問題ごとに
docstring に書く。式は wingopt の演算子(行列積 @・変数どうしの比較・連鎖比較)で、数式とほぼ同じ形
に書く。
関連:mip_compare.py(全方式で解いて表にする)、lp_problems.py(LP の例題)。
"""

from __future__ import annotations

import math
import random
from collections.abc import Callable

from wingopt import Model


def knapsack(seed: int, m: int, n: int) -> Model:
    """多次元ナップサック:重さの制限が m 種類あるとき、n 個の品物から価値の合計が最大の組を選ぶ。

        max  Σ_j v_j x_j                      (価値の合計)
        s.t. Σ_j w_ij x_j <= c_i  (i = 1..m)  (制限 i:重さ・体積など)
             x_j ∈ {0, 1}                     (品物 j を選ぶか)

    各制限 c_i は、全品物の合計の半分にする(どの制限も効く)。
    """
    rng = random.Random(seed)
    value = [rng.randint(10, 60) for _ in range(n)]
    weight = [[rng.randint(5, 40) for _ in range(n)] for _ in range(m)]
    capacity = [0.5 * sum(row) for row in weight]

    model = Model()
    x = model.add_vars("take", n, kind="binary", ub=1.0)
    model.add_constraint(weight @ x <= capacity, group="capacity")
    model.add_term("value", value @ x)
    model.add_level({"value": 1.0})
    model.set_sense("maximize")
    return model


def facility(seed: int, m: int, n: int) -> Model:
    """施設配置:m か所の候補地から倉庫を開く場所を選び、n 店舗の需要を最も安く満たす。

        min  Σ_i f_i y_i + Σ_ij c_ij d_j x_ij   (開設費 + 輸送費。c_ij は地図上の距離)
        s.t. Σ_i x_ij = 1           (j = 1..n)  (店舗 j の需要をちょうど満たす。x_ij は割合)
             x_ij <= y_i            (全 i, j)   (開いていない倉庫からは運べない)
             Σ_j d_j x_ij <= K_i y_i (i = 1..m) (倉庫 i の容量)
             0 <= x_ij <= 1、 y_i ∈ {0, 1}

    容量は全需要の 1.5 倍程度を m か所に分ける(全部開けば必ず満たせる)。
    """
    rng = random.Random(seed)
    sites = [(rng.uniform(0, 100), rng.uniform(0, 100)) for _ in range(m)]
    stores = [(rng.uniform(0, 100), rng.uniform(0, 100)) for _ in range(n)]
    demand = [rng.uniform(5, 15) for _ in range(n)]
    opening = [rng.uniform(300, 600) for _ in range(m)]
    capacity = [1.5 * sum(demand) * rng.uniform(0.7, 1.3) * 2 / m for _ in range(m)]
    ship = [[math.dist(p, q) * d for q, d in zip(stores, demand, strict=True)] for p in sites]

    model = Model()
    y = model.add_vars("open", m, kind="binary", ub=1.0)
    x = model.add_vars("serve", (m, n), ub=1.0)
    model.add_constraint(x.T @ ([1.0] * m) == 1, group="demand")
    model.add_constraint(*(x[:, j] <= y for j in range(n)), group="open_only")
    model.add_constraint(x @ demand <= capacity * y, group="capacity")
    model.add_term("opening", opening @ y)
    model.add_term("shipping", (x * ship).sum())
    model.add_level({"opening": 1.0, "shipping": 1.0})
    return model


def lot_sizing(seed: int, m: int, n: int) -> Model:
    """固定費付き生産計画:n 製品をロット単位で作る。作る製品には段取り費がかかる。資源は m 種類。

        max  Σ_j p_j x_j − Σ_j g_j z_j        (利益 − 段取り費)
        s.t. Σ_j a_ij x_j <= b_i  (i = 1..m)  (資源 i の使用量 <= 手持ち)
             0 <= x_j <= u_j z_j  (j = 1..n)  (段取りした製品だけ、売れるロット数 u_j まで作る)
             x_j ∈ Z(ロット数)、 z_j ∈ {0, 1}(段取りするか)

    資源は、全製品を売れるだけ作るのに要る量の 4 割だけ持たせる。
    """
    rng = random.Random(seed)
    profit = [rng.uniform(10, 30) for _ in range(n)]
    setup = [rng.uniform(20, 60) for _ in range(n)]
    market = [float(rng.randint(3, 8)) for _ in range(n)]
    usage = [[rng.uniform(1, 5) if rng.random() < 0.6 else 0.0 for _ in range(n)] for _ in range(m)]
    stock = [0.4 * sum(a * u for a, u in zip(row, market, strict=True)) for row in usage]

    model = Model()
    x = model.add_vars("lots", n, kind="integer", ub=market)
    z = model.add_vars("setup", n, kind="binary", ub=1.0)
    model.add_constraint(usage @ x <= stock, group="resource")
    model.add_constraint(0 <= x <= market * z, group="setup")
    model.add_term("profit", profit @ x - setup @ z)
    model.add_level({"profit": 1.0})
    model.set_sense("maximize")
    return model


# 名前と、(シード, m, n) からモデルを作る関数
PROBLEMS: dict[str, Callable[[int, int, int], Model]] = {
    "knapsack": knapsack,
    "facility": facility,
    "lot_sizing": lot_sizing,
}
