# パラメータ一覧

<!-- このファイルは `just gen-docs` が `wingopt params --format md` から生成する。手で編集しない。 -->

全エンジンの登録パラメータです。安定性が `planned` のものは宣言だけで、まだ効果はありません。

## wingopt.lp

| ID | 型 | 既定値 | 範囲 | 安定性 | 追加版 | 説明 |
| --- | --- | --- | --- | --- | --- | --- |
| `lp.presolve` | feature | `on` | `on \| off` | planned | 0.0.0 | 求解の前に前処理(presolve)でモデルを縮小する |
