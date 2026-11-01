# docs の注意

構成は README.md を参照。ここでは AI が間違えやすい点だけを書く。

- 生成ファイル(book/src/reference/parameters.md、architecture.md の依存グラフ)を編集しない。just gen-docs で更新する。
- 新しい用語を使う前に glossary.md に追加する。
- 構造・流れ・状態は Mermaid 図で示し、図の直後に「この図の読み方」を 1〜2 文で書く。1 図 15 ノードまで。
- 外部 CDN・外部画像を使わない(just docs-check がヘッドレスブラウザで検査する)。
- パラメータの印 <!-- wingopt:param ID --> は行全体に単独で書く。
- アルゴリズムの解説(book/src/techniques/)は学習用途でも使う。必ず次を含める:思想・考え方(なぜその手順で解けるのか)、
  数式による厳密な説明(問題の定式化・最適性条件・1 反復の更新式とその導出・停止条件・収束や終了の性質)、
  記号の定義、実装(ファイル・関数・許容誤差)との対応、ベースからの違い。数式は KaTeX($...$ / $$...$$)で書く。
- 行列の環境(pmatrix・bmatrix・array など)を使わない。mdbook-katex(duktape 版)が描画できず、生の LaTeX が出る
  (just docs-build の警告 "Rendering failed")。連立方程式は式を並べ、ブロック行列は表で書く。cases は使える。
