# wingopt

Rust で 0 から自作する最適化モデラー・ソルバーです。
モデラーとソルバーは中間表現(IR)を契約として分離し、Python などからはバインディング経由で使います。
現在は LP エンジン(単体法と、内点法のアフィンスケーリング法・主双対パス追跡法)まで実装しています。

```mermaid
flowchart LR
    py["Python パッケージ wingopt"] --> modeler["モデラー<br/>wingopt-modeler"]
    cli["CLI wingopt"] --> formats["ファイル形式<br/>wingopt-formats"]
    modeler --> ir[("IR<br/>wingopt-ir")]
    formats --> ir
    py --> solver["ソルバー<br/>wingopt-solver-api / -lp"]
    cli --> solver
    solver --> ir
    py --> verify["検証器<br/>wingopt-verify"]
    cli --> verify
    verify --> ir
```

この図の読み方:モデラーとソルバーは互いを知らず、どちらも IR だけに依存します。
両者をつなぐのは CLI と Python バインディング(合成ルート)です。

## クイックスタート

1. [mise](https://mise.jdx.dev/) をインストールする。
2. リポジトリのルートで `mise install` を実行する(Rust を含む全ツールが `.config/mise.toml` の版で揃う)。
3. `just` で操作の一覧を表示し、`just check-fast` で日常の確認、`just ci` で全検査を行う。

初回は `mise trust` で `.config/mise.toml` を信頼する必要があります。

## ディレクトリ

| ファイル/サブディレクトリ | 役割 |
| --- | --- |
| `Cargo.toml` | ワークスペース定義(メンバー・共通メタデータ・共通 lint・共通依存) |
| `Cargo.lock` | 依存の固定(CLI と開発環境の再現性のためコミットする) |
| `justfile` | 全操作の入口 |
| `CLAUDE.md` | Claude Code 向けの要点 |
| `.gitignore` | Git の除外設定(生成物はすべて `target/` 配下) |
| `.gitattributes` | 改行コード・バイナリ・生成ファイルの扱い |
| `.config/` | ツール設定の置き場所 |
| `.claude/` | Claude Code の設定・フック・スキル・サブエージェント |
| `.github/workflows/ci.yml` | CI 定義(GitHub 連携後に使う。`just ci` を呼ぶだけ) |
| `crates/` | ライブラリクレート(IR・検証器・ファイル形式・モデラー・ソルバー) |
| `apps/` | 実行ファイル(CLI) |
| `bindings/` | 他言語バインディング(Python) |
| `docs/` | mdBook・スライド・ADR・用語集 |
| `tools/` | 開発用ツール(xtask) |

詳しくは [docs/book/src/introduction.md](docs/book/src/introduction.md) と `just docs-serve` を参照してください。
