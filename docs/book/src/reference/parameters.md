# パラメータ一覧

<!-- このファイルは `just gen-docs` が `wingopt params --format md` から生成する。手で編集しない。 -->

全エンジンの登録パラメータです。安定性が `planned` のものは宣言だけで、まだ効果はありません。

## wingopt.lp

| ID | 型 | 既定値 | 範囲 | 安定性 | 追加版 | 説明 |
| --- | --- | --- | --- | --- | --- | --- |
| `lp.algorithm` | enum | `auto` | `auto \| simplex \| ipm` | experimental | 0.0.0 | LP のアルゴリズム(auto は simplex) |
| `lp.ipm.method` | enum | `auto` | `auto \| affine_scaling \| path_following \| mehrotra` | experimental | 0.0.0 | 内点法の方式(auto は mehrotra) |
| `lp.simplex.pricing` | enum | `auto` | `auto \| bland \| dantzig` | experimental | 0.0.0 | 単体法の入る変数の選び方(auto は dantzig) |
| `lp.presolve` | feature | `on` | `on \| off` | experimental | 0.0.0 | 求解の前に presolve でモデルを縮小する(固定変数・空の行・単一要素の行・空の列) |

## wingopt.mip

| ID | 型 | 既定値 | 範囲 | 安定性 | 追加版 | 説明 |
| --- | --- | --- | --- | --- | --- | --- |
| `mip.node_selection` | enum | `auto` | `auto \| depth_first \| best_first` | experimental | 0.0.0 | 分枝限定法で次に調べるノードの選び方(auto は best_first) |
