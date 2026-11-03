# crates/solver

ソルバーのポート(api)とエンジン(engines)です。モデラーには依存せず、IR だけを入力にします。I/O と標準出力は行いません。

- 依存してよい先:wingopt-ir、solver 内のクレート(エンジン → api)。
- 依存してはいけない先:modeler・formats・apps・bindings、エンジンどうし(例外は MIP → LP の 1 本。ADR 0011)。

```mermaid
flowchart LR
    lp["engines/lp/"] --> api["api/"] --> ir["wingopt-ir"]
    lp --> ir
    mip["engines/mip/"] --> lp
    mip --> api
```

この図の読み方:エンジンは api のトレイトを実装し、合成ルートは api だけを通してエンジンを使います。

| ファイル/サブディレクトリ | 役割 |
| --- | --- |
| `clippy.toml` | 配下の全クレートで I/O 系 API と出力マクロを禁止する |
| `CLAUDE.md` | この層で AI が間違えやすい点 |
| `api/` | wingopt-solver-api:Solver・SolverFactory・パラメータレジストリ・Observer |
| `engines/lp/` | wingopt-solver-lp:LP エンジン(単体法・内点法) |
| `engines/mip/` | wingopt-solver-mip:MIP エンジン(分枝限定法。LP 緩和は engines/lp を直接呼ぶ) |
| `engines/cp/` | wingopt-solver-cp:CP エンジン(伝播と深さ優先の探索。他のエンジンに依存しない) |
| `engines/ls/` | wingopt-solver-ls:局所探索エンジン(制約の違反量の重み付きの和を減らす。他のエンジンに依存しない) |

将来は `linalg/`・`orchestrator/` を置く予定です。
