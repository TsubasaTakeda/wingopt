# 開発ガイド

開発環境は mise で揃え、操作はすべて just から行います。完了の定義は `just ci` が通ることです。

## 環境構築

1. [mise](https://mise.jdx.dev/) をインストールする。
2. リポジトリのルートで `mise trust` と `mise install` を実行する(バージョンは `.config/mise.toml`)。
3. `just` で操作の一覧を表示する。

スライドの PDF 化と docs-check は、npm で取得するヘッドレス Chrome(puppeteer)を使います。`just node-deps` の初回に取得されます。

## just コマンド

| レシピ | 内容 |
| --- | --- |
| `check-fast` | 日常の確認(整形・clippy・テスト) |
| `ci` | 全検査(CI もこれだけを呼ぶ) |
| `lint` | 整形・clippy・typos・markdownlint・Python lint・size-check |
| `test` | cargo-nextest と doctest |
| `arch-check` / `deny` | 依存ルール / 依存の検査 |
| `netless-test` / `offline-build` | 通信なしのテスト(Linux)/ ビルド |
| `py-dev` / `py-test` / `py-lint` / `py-build` | Python バインディング(`py-build` は出力先を引数に取れる。ベンチマークはこの wheel を固定して入れる) |
| `gen-docs` / `docs-build` / `docs-serve` / `docs-check` | ドキュメント |
| `slides` | スライドの PDF 化 |
| `lp-compare` | LP の全アルゴリズムを同じ問題で解いて比べる表 |
| `mip-compare` | MIP の全手法(ノードの選び方)を同じ問題で解いて比べる表 |

## パラメータの追加手順

```mermaid
flowchart LR
    spec["ParamSpec を登録<br/>(engines/*/src/params.rs)"] --> page["解説ページに印を書く<br/>(techniques/)"] --> test["効果テスト<br/>(planned 以外)"] --> gen["just gen-docs"] --> check["just docs-check"]
```

この図の読み方:左から順に行います。パラメータの唯一の情報源は `ParamSpec` で、パラメータ一覧ページは生成ファイルです(手で編集しない)。手順の詳細は skill `add-parameter` にあります。
