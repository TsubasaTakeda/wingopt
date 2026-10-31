"""just lp-compare で解く、意味の分かる LP の例題(輸送問題・生産計画・栄養計画)。

データはシード付きで生成する。
どれも実行可能で有界になるようにデータを作る。大きさ m × n の意味は問題ごとに docstring に書く。
式は wingopt の演算子(行列積 @・連鎖比較 lo <= e <= hi)で、数式とほぼ同じ形に書く。
関連:lp_compare.py(全方式で解いて表にする)。
"""

from __future__ import annotations

import math
import random
from collections.abc import Callable

from wingopt import Model


def transport(seed: int, m: int, n: int) -> Model:
    """輸送問題:m か所の工場から n 店舗へ、需要を満たす最も安い運び方。

        min  Σ_ij c_ij X_ij                   (輸送費。c_ij は地図上の工場 i と店舗 j の距離)
        s.t. Σ_j X_ij <= s_i     (i = 1..m)   (工場 i の供給量)
             Σ_i X_ij >= d_j     (j = 1..n)   (店舗 j の需要量)
             X_ij >= 0

    供給の合計は需要の合計の 1.2 倍にして、必ず運べるようにする。
    """
    rng = random.Random(seed)
    plants = [(rng.uniform(0, 100), rng.uniform(0, 100)) for _ in range(m)]
    stores = [(rng.uniform(0, 100), rng.uniform(0, 100)) for _ in range(n)]
    cost = [[math.dist(p, q) for q in stores] for p in plants]
    demand = [rng.uniform(10, 30) for _ in range(n)]
    weights = [rng.uniform(0.5, 1.5) for _ in range(m)]
    supply = [1.2 * sum(demand) * w / sum(weights) for w in weights]

    model = Model()
    x = model.add_vars("ship", (m, n))  # X_ij >= 0(下限の既定は 0)
    model.add_constraint(x @ ([1.0] * n) <= supply, group="supply")
    model.add_constraint(x.T @ ([1.0] * m) >= demand, group="demand")
    model.add_term("cost", (x * cost).sum())
    model.add_level({"cost": 1.0})
    return model


def production(seed: int, m: int, n: int) -> Model:
    """生産計画:m 種類の資源(機械の時間・材料)を使って n 製品を作り、利益を最大にする。

        max  Σ_j p_j x_j                      (利益。p_j は製品 j の単位利益)
        s.t. Σ_j a_ij x_j <= b_i  (i = 1..m)  (資源 i の使用量 <= 手持ち)
             0 <= x_j <= u_j      (j = 1..n)  (売れる量 u_j まで)

    資源は、全製品を売れる量まで作るのに要る量の半分だけ持たせ、どの資源も効くようにする。
    """
    rng = random.Random(seed)
    profit = [rng.uniform(5, 20) for _ in range(n)]
    market = [rng.uniform(10, 50) for _ in range(n)]
    # 製品は資源の約半分を使う(使わない資源の係数は 0)
    usage = [[rng.uniform(1, 5) if rng.random() < 0.5 else 0.0 for _ in range(n)] for _ in range(m)]
    stock = [0.5 * sum(a * u for a, u in zip(row, market, strict=True)) for row in usage]

    model = Model()
    x = model.add_vars("make", n)
    model.add_constraint(usage @ x <= stock, group="resource")
    model.add_constraint(0 <= x <= market, group="market")
    model.add_term("profit", profit @ x)
    model.add_level({"profit": 1.0})
    model.set_sense("maximize")
    return model


def diet(seed: int, m: int, n: int) -> Model:
    """栄養計画:n 種類の食品の量を決め、m 種類の栄養素を目安の範囲に収めて、費用を最小にする。

        min  Σ_j c_j x_j                      (費用。c_j は食品 j の 1 食分の値段)
        s.t. l_i <= Σ_j N_ij x_j <= h_i       (栄養素 i の摂取量を下限 l_i 〜 上限 h_i に)
             0 <= x_j <= 5                    (1 日に食品 j を 5 食分まで)

    全食品を 2.5 食分ずつ食べたときの摂取量の 0.8〜1.3 倍を範囲にして、必ず満たせるようにする。
    """
    rng = random.Random(seed)
    price = [rng.uniform(1, 10) for _ in range(n)]
    nutrition = [[rng.uniform(0, 10) for _ in range(n)] for _ in range(m)]
    typical = [2.5 * sum(row) for row in nutrition]

    model = Model()
    x = model.add_vars("eat", n, ub=5.0)
    low, high = [0.8 * t for t in typical], [1.3 * t for t in typical]
    model.add_constraint(low <= nutrition @ x <= high, group="nutrient")
    model.add_term("cost", price @ x)
    model.add_level({"cost": 1.0})
    return model


# 名前と、(シード, m, n) からモデルを作る関数
PROBLEMS: dict[str, Callable[[int, int, int], Model]] = {
    "transport": transport,
    "production": production,
    "diet": diet,
}
