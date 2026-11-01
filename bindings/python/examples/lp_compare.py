"""LP の全アルゴリズム(単体法・内点法の各方式)を同じ問題で解き、結果を表で比べる(just lp-compare)。

意味の分かる例題(輸送問題・生産計画・栄養計画。lp_problems.py)をシード付きで作り、各方式の状態・目的値・
反復回数・求解時間と、先頭の方式(Bland の規則の単体法)との目的値の差を出す。
ベースと発展形の比較の入口で、外部ソルバーとの比較は別リポジトリ(wingopt-bench)で行う。
関連:lp_problems.py、../wingopt/backend.py。
"""

from __future__ import annotations

import argparse
import unicodedata
from itertools import product
from typing import Any

from lp_problems import PROBLEMS

from wingopt import Config, NativeBackend

VARIANTS: list[tuple[str, dict[str, bool | int | float | str]]] = [
    ("simplex.bland", {"lp.algorithm": "simplex", "lp.simplex.pricing": "bland"}),
    ("simplex.dantzig", {"lp.algorithm": "simplex", "lp.simplex.pricing": "dantzig"}),
    ("ipm.affine_scaling", {"lp.algorithm": "ipm", "lp.ipm.method": "affine_scaling"}),
    ("ipm.path_following", {"lp.algorithm": "ipm", "lp.ipm.method": "path_following"}),
    ("ipm.mehrotra", {"lp.algorithm": "ipm", "lp.ipm.method": "mehrotra"}),
]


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
    parser.add_argument(
        "--problems",
        default=",".join(PROBLEMS),
        help=f"例題の並び(カンマ区切り、{', '.join(PROBLEMS)})",
    )
    parser.add_argument("--sizes", default="4x6,10x15,20x30", help="m x n の並び(意味は例題ごと)")
    parser.add_argument(
        "--presolve", choices=["on", "off", "both"], default="on", help="presolve の有無"
    )
    args = parser.parse_args()
    backend = NativeBackend("wingopt.lp")
    rows: list[list[str]] = []
    cases = product(args.problems.split(","), args.sizes.split(","), range(1, args.seeds + 1))
    for problem, size, seed in cases:
        m, n = (int(v) for v in size.split("x"))
        ir = PROBLEMS[problem](seed, m, n).build()
        name = f"{problem} {m}x{n}#{seed}"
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
