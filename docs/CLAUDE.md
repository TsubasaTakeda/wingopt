# docs の注意

構成は README.md を参照。ここでは AI が間違えやすい点だけを書く。

- 生成ファイル(book/src/reference/parameters.md、architecture.md の依存グラフ)を編集しない。just gen-docs で更新する。
- 新しい用語を使う前に glossary.md に追加する。
- 構造・流れ・状態は Mermaid 図で示し、図の直後に「この図の読み方」を 1〜2 文で書く。1 図 15 ノードまで。
- 外部 CDN・外部画像を使わない(just docs-check がヘッドレスブラウザで検査する)。
- パラメータの印 <!-- wingopt:param ID --> は行全体に単独で書く。
