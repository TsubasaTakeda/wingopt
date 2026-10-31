"""LP の全アルゴリズム(単体法・内点法の各方式)を同じ問題で解き、結果を表で比べる(just lp-compare)。

シード付きで実行可能・有界な LP を生成し、各方式の状態・目的値・反復回数・求解時間と、
先頭の方式(Bland の規則の単体法)との目的値の差を出す。
ベースと発展形の比較の入口で、外部ソルバーとの比較は別リポジトリ(wingopt-bench)で行う。
関連:../wingopt/backend.py。
"""

from __future__ import annotations

import argparse
import math
import random
import unicodedata
from itertools import product
from typing import Any

from wingopt import Config, Model, NativeBackend

VARIANTS: list[tuple[str, dict[str, bool | int | float | str]]] = [
    ("simplex.bland", {"lp.algorithm": "simplex", "lp.pricing": "bland"}),
    ("simplex.dantzig", {"lp.algorithm": "simplex", "lp.pricing": "dantzig"}),
    ("ipm.affine_scaling", {"lp.algorithm": "ipm", "lp.ipm.method": "affine_scaling"}),
    ("ipm.path_following", {"lp.algorithm": "ipm", "lp.ipm.method": "path_following"}),
    ("ipm.mehrotra", {"lp.algorithm": "ipm", "lp.ipm.method": "mehrotra"}),
]


def random_lp(seed: int, rows: int, cols: int) -> Model:
    """点 x0 が満たすように各行の上下限を決めた、実行可能で有界な LP を作る。"""
    rng = random.Random(seed)
    lbs = [rng.uniform(-5.0, 0.0) for _ in range(cols)]
    ubs = [rng.uniform(1.0, 10.0) for _ in range(cols)]
    x0 = [rng.uniform(lo, up) for lo, up in zip(lbs, ubs, strict=True)]
    model = Model()
    x = model.add_vars("x", cols, lb=lbs, ub=ubs)
    for i in range(rows):
        # 約半分の係数が 0 の行
        coefs = [rng.uniform(-3.0, 3.0) if rng.random() < 0.5 else 0.0 for _ in range(cols)]
        activity = sum(a * v for a, v in zip(coefs, x0, strict=True))
        slack = rng.uniform(0.0, 2.0)
        kind = rng.randrange(4)
        lower = -math.inf if kind == 0 else activity - (0.0 if kind == 2 else slack)
        upper = math.inf if kind == 1 else activity + (0.0 if kind == 2 else slack)
        model.add_constraint((coefs @ x).between(lower, upper), group=f"row{i}")
    model.add_term("obj", [rng.uniform(-2.0, 2.0) for _ in range(cols)] @ x)
    model.add_level({"obj": 1.0})
    model.set_sense("minimize" if rng.random() < 0.5 else "maximize")
    return model


HEADER = ["問題", "方式", "状態", "目的値", "反復", "時間 [ms]", "基準との差"]
# 数値の列は右寄せにする
RIGHT_ALIGNED = {3, 4, 5, 6}


def cells(name: str, variant: str, raw: dict[str, Any], reference: float | None) -> list[str]:
    """表の 1 行のセル。"""
    levels = raw.get("levels") or [{}]
    value = levels[0].get("value")
    diff = "-" if value is None or reference is None else f"{abs(value - reference):.1e}"
    value_text = "-" if value is None else f"{value:.6f}"
    secs = raw["run_info"]["solve_secs"]
    return [name, variant, raw["status"], value_text, str(raw["work"]), f"{secs * 1e3:.2f}", diff]


def width(text: str) -> int:
    """端末での表示幅(全角文字は 2)。"""
    return sum(2 if unicodedata.east_asian_width(ch) in "WF" else 1 for ch in text)


def render(rows: list[list[str]]) -> str:
    """列の幅を揃えた Markdown の表にする。"""
    widths = [max(width(r[i]) for r in [HEADER, *rows]) for i in range(len(HEADER))]

    def line(row: list[str]) -> str:
        padded = []
        for i, text in enumerate(row):
            pad = " " * (widths[i] - width(text))
            padded.append(pad + text if i in RIGHT_ALIGNED else text + pad)
        return "| " + " | ".join(padded) + " |"

    rule = "|" + "|".join(
        "-" * (w + 1) + ":" if i in RIGHT_ALIGNED else "-" * (w + 2) for i, w in enumerate(widths)
    )
    return "\n".join([line(HEADER), rule + "|", *(line(r) for r in rows)])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--seeds", type=int, default=3, help="大きさごとの問題の数")
    parser.add_argument("--sizes", default="10x8,30x20,60x40", help="行x列 の並び(カンマ区切り)")
    parser.add_argument(
        "--presolve", choices=["on", "off", "both"], default="on", help="presolve の有無"
    )
    args = parser.parse_args()
    backend = NativeBackend("wingopt.lp")
    rows: list[list[str]] = []
    for size in args.sizes.split(","):
        n_rows, n_cols = (int(v) for v in size.split("x"))
        for seed in range(1, args.seeds + 1):
            ir = random_lp(seed, n_rows, n_cols).build()
            name = f"{n_rows}x{n_cols}#{seed}"
            reference: float | None = None
            settings = ["on", "off"] if args.presolve == "both" else [args.presolve]
            for (variant, params), presolve in product(VARIANTS, settings):
                config = Config(params={**params, "lp.presolve": presolve == "on"}, verify="final")
                raw = backend.solve(ir, config)
                value = (raw.get("levels") or [{}])[0].get("value")
                if reference is None:
                    reference = value
                label = variant if len(settings) == 1 else f"{variant} (presolve {presolve})"
                rows.append(cells(name, label, raw, reference))
    print(render(rows))


if __name__ == "__main__":
    main()
