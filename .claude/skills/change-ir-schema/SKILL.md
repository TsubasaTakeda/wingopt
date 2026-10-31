---
name: change-ir-schema
description: IR の型(wingopt-ir)の形や意味を変えるときの手順(スキーマ版・旧版の読み込み・golden・互換性表)。IR スキーマの変更は着手前にユーザーの確認を取る。
---

# IR スキーマの変更

IR はモデラーとソルバーの契約なので、変更の影響は全体に及びます。着手前に確認を取ります。

## 手順

1. `crates/shared/ir/src/model.rs` の `SCHEMA_VERSION` を 1 上げる。
2. 旧版の読み込み(変換)を `crates/formats` に実装する。旧版のファイルも読めるようにする。
3. 新しい golden ファイルを `crates/formats/tests/golden/v<新版>/` に `wingopt ir convert` で作る。旧版の golden は消さない・編集しない。
4. `crates/formats/tests/` に、旧版の golden が読めること・新版の golden が一致することのテストを足す。
5. `docs/book/src/ir/compatibility.md` の版ごとの対応表を更新する。Python の型スタブや Log 変換に影響があれば揃える。
6. ADR を書く(skill: write-adr)。
7. `just check-fast` と `just py-test` を通す。

## 完了条件

- 旧版と新版の両方の golden のテストが通る。互換性表に新しい行がある。
