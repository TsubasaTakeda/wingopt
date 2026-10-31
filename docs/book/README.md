# docs/book

mdBook のソースです。`just docs-build` で `target/docs/book` に出力し、`just docs-serve` でプレビューします。目次は `src/SUMMARY.md` です。

| ファイル/サブディレクトリ | 役割 |
| --- | --- |
| `book.toml` | mdBook の設定(出力先・プリプロセッサ・同梱 JS) |
| `assets/mermaid.min.js` | 同梱の Mermaid 11.6.0(MIT、mdbook-mermaid 0.17.1 から取得)。手で編集しない |
| `assets/mermaid-init.js` | ページ読み込み時に Mermaid 図を描画する初期化スクリプト |
| `src/` | 各ページ(目次は `src/SUMMARY.md`) |

| プリプロセッサ | 内容 |
| --- | --- |
| mdbook-katex | 数式をビルド時に MathML へ変換する(CSS・フォント不要) |
| mdbook-mermaid | ` ```mermaid ` のブロックを描画用の要素に変える |
| param-table(xtask) | `<!-- wingopt:param ID -->` の位置にパラメータの表を差し込む |

`src/reference/parameters.md` と `src/architecture.md` の依存グラフは `just gen-docs` が生成します。手で編集しないでください。
