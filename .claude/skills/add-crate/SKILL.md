---
name: add-crate
description: ワークスペースに新しいクレートを追加するときの手順(配置・登録・lint 継承・依存ルール・README・ADR)。クレートの追加は着手前にユーザーの確認を取る。
---

# クレートの追加

クレートの追加は設計判断です。着手前にユーザーへ提案して確認を取ります。

## 手順

1. 配置場所を決める(層の README と `docs/book/src/architecture.md` の将来構成を見る)。パッケージ名は `wingopt-` 接頭辞、ディレクトリ名は短い名前。
2. ルートの `Cargo.toml` の `members` と `[workspace.dependencies]` に登録する。
3. クレートの `Cargo.toml` で `version`・`edition`・`rust-version`・`publish` を `.workspace = true` で継承し、`[lints] workspace = true` を書く。`license` は書かない。
4. `.config/architecture.toml` に層と依存してよい先を登録する。
5. `lib.rs` の先頭に、役割と依存ルールを 3〜5 行の `//!` で書く。全ファイルの先頭に役割の説明を書く。
6. クレートの `README.md`(ファイルと役割の表、依存してよい先・いけない先)を作り、親の README の表にも載せる。
7. ADR が必要か判断する(新しい層や依存方向の変更なら書く。skill: write-adr)。
8. `just gen-docs`(依存グラフの更新)と `just arch-check`・`just size-check`・`just check-fast` を通す。

## 完了条件

- `just arch-check` と `just size-check` が成功し、依存グラフに新しいクレートが出ている。
