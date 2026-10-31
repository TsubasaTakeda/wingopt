---
name: write-adr
description: 設計判断記録(ADR)を docs/adr/ に書く手順。設計に関わる判断(クレート追加・依存方向・新しいツール・形式の変更など)をしたら使う。
---

# ADR の書き方

## 手順

1. `docs/adr/` の最大番号に 1 を足した番号を使う(4 桁の連番)。
2. `docs/adr/0000-template.md` を写し、`NNNN-短い英語の題名.md` で保存する。
3. 状態・日付・背景・決定・結果を、1 ページ以内で書く。比較した案は表にする。
4. 置き換える ADR があれば、古い方の状態を「置き換え(新しい番号)」にする。
5. `docs/adr/README.md` の表に足す。用語は `docs/glossary.md` に揃える。
6. `just markdownlint` と `just size-check` を通す。

## 完了条件

- 1 ページ以内で、README の表に載っている。
