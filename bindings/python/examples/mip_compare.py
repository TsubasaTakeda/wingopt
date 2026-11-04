"""MIP の全手法(ベースと工夫ごとの方式)を同じ問題で解き、結果を表で比べる(just mip-compare)。

意味の分かる例題(ナップサック・施設配置・固定費付き生産計画。mip_problems.py)をシード付きで作り、各方式の
状態・目的値・限界・ギャップ・ノード数・LP 反復回数・時間と、先頭の方式(ベース)との差を出す。
時間制限(--time-limit)で止まると状態が feasible / not_found になり、限界とギャップで進み具合を
比べる。
関連:mip_problems.py、compare_table.py、lp_compare.py。
"""

from __future__ import annotations

import argparse
from itertools import product
from typing import Any

from compare_table import difference, number, render
from mip_problems import PROBLEMS

from wingopt import Config, NativeBackend

Params = dict[str, bool | int | float | str]
# ベース(深さ優先・最初から解く・添字最小で分枝・ヒューリスティックなし・目的値の整数性なし・
# 伝播なし)。各方式は工夫を 1 つ足したもの
BASE: Params = {
    "mip.node_selection": "depth_first",
    "mip.warm_start": False,
    "mip.branching": "first",
    "mip.rounding": False,
    "mip.lock_rounding": False,
    "mip.fix_and_resolve": False,
    "mip.one_opt": False,
    "mip.diving": False,
    "mip.objective_integrality": False,
    "mip.propagation": False,
}

VARIANTS: list[tuple[str, Params]] = [
    ("base", BASE),
    ("best_first", {**BASE, "mip.node_selection": "best_first"}),
    ("hybrid", {**BASE, "mip.node_selection": "hybrid"}),
    ("warm_start", {**BASE, "mip.warm_start": True}),
    ("most_fractional", {**BASE, "mip.branching": "most_fractional"}),
    ("pseudocost", {**BASE, "mip.branching": "pseudocost"}),
    ("reliability", {**BASE, "mip.branching": "reliability"}),
    ("rounding", {**BASE, "mip.rounding": True}),
    ("lock_rounding", {**BASE, "mip.lock_rounding": True}),
    ("fix_and_resolve", {**BASE, "mip.fix_and_resolve": True}),
    ("one_opt", {**BASE, "mip.rounding": True, "mip.one_opt": True}),
    ("diving", {**BASE, "mip.diving": True}),
    ("objective_integrality", {**BASE, "mip.objective_integrality": True}),
    ("propagation", {**BASE, "mip.propagation": True}),
    ("default-most_fractional", {"mip.branching": "most_fractional"}),
    ("default-nodiving", {"mip.diving": False}),
    (
        "default-noheuristics",
        {
            "mip.lock_rounding": False,
            "mip.fix_and_resolve": False,
            "mip.one_opt": False,
            "mip.diving": False,
        },
    ),
    ("default", {}),
]

HEADER = [
    "問題",
    "方式",
    "状態",
    "目的値",
    "限界",
    "ギャップ",
    "ノード",
    "LP 反復",
    "時間 [ms]",
    "基準との差",
]
# 数値の列は右寄せにする
RIGHT_ALIGNED = {3, 4, 5, 6, 7, 8, 9}


def gap(value: float | None, bound: float | None) -> str:
    """暫定値と限界の相対差 |v − b| / max(1, |v|)(どちらかが無ければ -)。"""
    if value is None or bound is None:
        return "-"
    return f"{abs(value - bound) / max(1.0, abs(value)):.1e}"


def cells(name: str, variant: str, raw: dict[str, Any], reference: float | None) -> list[str]:
    """表の 1 行のセル。"""
    level = (raw.get("levels") or [{}])[0]
    value, bound = level.get("value"), level.get("bound")
    secs = raw["run_info"]["solve_secs"]
    return [
        name,
        variant,
        raw["status"],
        number(value, 2),
        number(bound, 2),
        gap(value, bound),
        str(raw["nodes"]),
        str(raw["work"]),
        f"{secs * 1e3:.1f}",
        difference(value, reference),
    ]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--seeds", type=int, default=3, help="大きさごとの問題の数")
    parser.add_argument(
        "--problems", default=",".join(PROBLEMS), help=f"例題の並び({', '.join(PROBLEMS)})"
    )
    parser.add_argument("--sizes", default="3x10,4x15,5x20", help="m x n の並び(意味は例題ごと)")
    parser.add_argument("--time-limit", type=float, default=2.0, help="1 回の求解の時間制限 [秒]")
    args = parser.parse_args()
    backend = NativeBackend("wingopt.mip")
    rows: list[list[str]] = []
    cases = product(args.problems.split(","), args.sizes.split(","), range(1, args.seeds + 1))
    for problem, size, seed in cases:
        m, n = (int(v) for v in size.split("x"))
        ir = PROBLEMS[problem](seed, m, n).build()
        name = f"{problem} {m}x{n}#{seed}"
        reference: float | None = None
        for k, (variant, params) in enumerate(VARIANTS):
            config = Config(params=params, time_limit=args.time_limit, verify="final")
            raw = backend.solve(ir, config)
            value = (raw.get("levels") or [{}])[0].get("value")
            if k == 0:
                reference = value
            rows.append(cells(name, variant, raw, reference))
    print(render(HEADER, rows, RIGHT_ALIGNED))


if __name__ == "__main__":
    main()
