# 0007: 開発ツールチェーン(just、mise、uv、mdBook、Marp)

- 状態:採用
- 日付:2026-10-31

## 背景

開発環境を誰でも同じ版で再現でき、ローカルと CI で同じ検査が走るようにしたい。

## 決定

| 役割 | ツール | 備考 |
| --- | --- | --- |
| 版の固定 | mise(`.config/mise.toml`) | Rust を含む全ツール。rust-toolchain.toml は使わない(mise の components で rustfmt・clippy を入れる) |
| 操作の入口 | just | CI も `just ci` だけを呼ぶ |
| Python | uv + maturin | Python 固有の設定は `bindings/python` に閉じ込める |
| ドキュメント | mdBook + mdbook-katex + mdbook-mermaid | 出力は `target/docs/book` |
| スライド | Marp CLI + mermaid-cli | 出力は `target/slides` |

生成物はすべて `target/` 配下に出力する。

## 結果

`mise install` だけで環境が揃う。mdbook-katex は配布バイナリが無いため crates.io からビルドし、Windows でも動く duktape を使う。
