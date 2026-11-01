"""手法の比較表(just lp-compare・just mip-compare)の書式:列の幅を揃えた Markdown の表。

全角文字は端末で 2 文字分の幅になるので、幅は東アジアの文字幅で数える。
関連:lp_compare.py、mip_compare.py。
"""

from __future__ import annotations

import unicodedata


def width(text: str) -> int:
    """端末での表示幅(全角文字は 2)。"""
    return sum(2 if unicodedata.east_asian_width(ch) in "WF" else 1 for ch in text)


def number(value: float | None, digits: int = 6) -> str:
    """数の表示(無ければ -)。"""
    return "-" if value is None else f"{value:.{digits}f}"


def difference(value: float | None, reference: float | None) -> str:
    """基準との差の絶対値(どちらかが無ければ -)。"""
    return "-" if value is None or reference is None else f"{abs(value - reference):.1e}"


def render(header: list[str], rows: list[list[str]], right_aligned: set[int]) -> str:
    """列の幅を揃えた Markdown の表にする。`right_aligned` の列(数値)は右寄せにする。"""
    widths = [max(width(r[i]) for r in [header, *rows]) for i in range(len(header))]

    def line(row: list[str]) -> str:
        padded = []
        for i, text in enumerate(row):
            pad = " " * (widths[i] - width(text))
            padded.append(pad + text if i in right_aligned else text + pad)
        return "| " + " | ".join(padded) + " |"

    rule = "|" + "|".join(
        "-" * (w + 1) + ":" if i in right_aligned else "-" * (w + 2) for i, w in enumerate(widths)
    )
    return "\n".join([line(header), rule + "|", *(line(r) for r in rows)])
