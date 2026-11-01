# docs

ドキュメントの置き場所です。Markdown で書き、HTML(mdBook)とスライド PDF(Marp)をローカルだけで生成します。外部 CDN からは何も読み込みません。

| ファイル/サブディレクトリ | 役割 |
| --- | --- |
| `glossary.md` | 用語集(用語の正本。mdBook からも取り込む) |
| `CLAUDE.md` | ドキュメントで AI が間違えやすい点 |
| `book/` | mdBook(`just docs-build` で `target/docs/book` に出力) |
| `slides/` | Marp のスライドとドキュメント検査のスクリプト |
| `adr/` | 設計判断記録 |
| `issues.md` | wingopt-bench とのやり取り(課題と返答)。両方の側で上書きする作業用のファイルで、コミットしない |
