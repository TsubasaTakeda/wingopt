# wingopt の全操作の入口。`just` だけでレシピ一覧を表示する。
# ツールのバージョンは .config/mise.toml、各ツールの設定は .config/ 配下にある。
# CI もこのファイルの `ci` レシピだけを呼ぶ(ローカルと CI の検査内容を一致させるため)。

# Windows では pwsh を使い、日本語の出力が文字化けしないよう UTF-8 にする
set windows-shell := ["pwsh.exe", "-NoLogo", "-NoProfile", "-Command", "[Console]::OutputEncoding = [Text.Encoding]::UTF8;"]

xtask := "cargo run --quiet --locked -p wingopt-xtask --"

# レシピ一覧を表示する
default:
    @just --list --unsorted

# ===== 整形と lint =====

# Rust と Python のコードを整形する
fmt: py-sync
    cargo fmt --all
    cd bindings/python && uv run --locked ruff format .

# 整形済みかを確認する(変更はしない)
fmt-check: py-sync
    cargo fmt --all --check
    cd bindings/python && uv run --locked ruff format --check .

# clippy を全ターゲットで実行し、警告をエラーにする
clippy:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# スペルチェック
typos:
    typos --config .config/typos.toml

# Markdown の lint
markdownlint:
    markdownlint-cli2 --config .config/markdownlint.yaml "**/*.md" "#target" "#**/node_modules" "#**/.venv"

# 全 lint(整形・clippy・スペル・Markdown・Python・サイズ)
lint: fmt-check clippy typos markdownlint py-lint size-check

# ファイル行数・ディレクトリ要素数・先頭の説明・README の表を検査する
size-check:
    {{ xtask }} size-check

# ===== テストと検査 =====

# 全テスト(nextest は doctest を実行しないため別途 cargo test --doc。cdylib の wingopt-py は doctest 非対応)
test:
    cargo nextest run --workspace --locked --config-file .config/nextest.toml
    cargo test --workspace --doc --locked --exclude wingopt-py

# 依存ルール(.config/architecture.toml)を検査する
arch-check:
    {{ xtask }} arch-check

# 依存のライセンス・禁止クレート・脆弱性・取得元を検査する
deny:
    cargo deny --config .config/deny.toml check

# ネットワーク名前空間を切ってテストを実行する(Linux のみ)
[linux]
netless-test:
    cargo nextest run --workspace --locked --no-run --config-file .config/nextest.toml
    unshare --map-root-user --net cargo nextest run --workspace --locked --offline --config-file .config/nextest.toml

# ネットワーク名前空間を切ってテストを実行する(Linux のみ)
[macos]
[windows]
netless-test:
    @echo "netless-test は Linux 専用のためスキップします"

# 依存取得の通信なしでビルドできるかを確認する
offline-build:
    cargo build --workspace --locked --offline

# 日常の短い確認(整形・clippy・テスト)
check-fast: fmt-check clippy test

# 全検査。CI はこのレシピだけを呼ぶ
ci: lint test arch-check deny netless-test offline-build py-test docs-check slides

# ===== Python バインディング =====

# Python の開発用依存を揃える
[working-directory: 'bindings/python']
py-sync:
    uv sync --locked

# ネイティブ拡張をビルドして開発環境にインストールする
[working-directory: 'bindings/python']
py-dev: py-sync
    uv run --locked maturin develop --uv

# Python のテスト
[working-directory: 'bindings/python']
py-test: py-dev
    uv run --locked pytest

# Python の lint と型チェック
[working-directory: 'bindings/python']
py-lint: py-sync
    uv run --locked ruff check .
    uv run --locked mypy

# リリースビルドの wheel を作る。出力先は既定で target/wheels(wingopt-bench は自分の vendor/ を絶対パスで渡す)
[working-directory: 'bindings/python']
py-build out="../../target/wheels": py-sync
    uv run --locked maturin build --release --out "{{ out }}"

# ===== ドキュメントとスライド =====

# 生成ファイル(パラメータ一覧・依存グラフ)を更新する
gen-docs:
    {{ xtask }} gen-docs

# mdBook を target/docs/book にビルドする
docs-build:
    mdbook build docs/book

# mdBook をローカルでプレビューする
docs-serve:
    mdbook serve docs/book --open

# 生成ファイルの鮮度・パラメータ参照・Mermaid 図・外部 URL の読み込みを検査する
docs-check: docs-build node-deps
    {{ xtask }} docs-check
    node docs/slides/check-mermaid.mjs
    node docs/slides/check-offline.mjs target/docs/book

# docs/slides/*.md を target/slides に PDF 化する
slides: node-deps
    node docs/slides/build.mjs

# スライドとドキュメント検査用の npm 依存を揃える
[working-directory: 'docs/slides']
node-deps:
    npm ci --no-audit --no-fund

# LP の全アルゴリズムを同じ問題で解き、状態・目的値・反復回数・時間を表で比べる(引数は --seeds / --sizes)
[working-directory: 'bindings/python']
lp-compare *args: py-dev
    uv run --locked python examples/lp_compare.py {{ args }}

# MIP の全手法(ノードの選び方)を同じ問題で解き、目的値・限界・ギャップ・作業量・時間を表で比べる(引数は --problems / --sizes / --seeds / --time-limit)
[working-directory: 'bindings/python']
mip-compare *args: py-dev
    uv run --locked python examples/mip_compare.py {{ args }}
