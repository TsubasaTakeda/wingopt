# アーキテクチャ

wingopt は層ごとにクレートを分け、依存してよい向きを `.config/architecture.toml` で定めています。`just arch-check` が cargo metadata と照合し、違反があれば失敗します。

## 層構成と依存ルール

| 層 | クレート | 依存してよい wingopt クレート |
| --- | --- | --- |
| shared | wingopt-ir | なし |
| shared | wingopt-verify | wingopt-ir |
| formats | wingopt-formats | wingopt-ir |
| modeler | wingopt-modeler | wingopt-ir |
| solver | wingopt-solver-api | wingopt-ir |
| solver | wingopt-solver-lp | wingopt-ir, wingopt-solver-api |
| solver | wingopt-solver-mip | wingopt-ir, wingopt-solver-api, wingopt-solver-lp(LP 緩和のため。ADR 0011) |
| solver | wingopt-solver-cp | wingopt-ir, wingopt-solver-api(テストだけ wingopt-verify。ADR 0025) |
| solver | wingopt-solver-ls | wingopt-ir, wingopt-solver-api(テストだけ wingopt-verify。ADR 0026) |
| app | wingopt-cli | すべて(合成ルート) |
| binding | wingopt-py | すべて(合成ルート) |
| tool | wingopt-xtask | なし(cargo metadata を読むだけ) |

- modeler と solver は互いに依存しない。両者が依存してよいのは shared と formats だけ。
- エンジンどうしは依存しない。例外は MIP → LP の 1 本だけ(LP 緩和を IR を経由せずに解くため)。
- shared・solver・formats では I/O と標準出力を clippy で禁止している(`clippy.toml`)。ログは Observer 経由で返す。
- unsafe はワークスペース全体で禁止(`unsafe_code = "forbid"`)。例外は将来の C バインディングだけ。

## 依存グラフ

次の図は `just gen-docs` が `xtask arch-check --graph` から生成します(開発ツール層は除く)。手で編集しないでください。

<!-- wingopt:generated dependency-graph begin -->

```mermaid
flowchart TD
    wingopt_ir["wingopt-ir"]
    wingopt_verify["wingopt-verify"]
    wingopt_formats["wingopt-formats"]
    wingopt_modeler["wingopt-modeler"]
    wingopt_solver_api["wingopt-solver-api"]
    wingopt_solver_lp["wingopt-solver-lp"]
    wingopt_solver_mip["wingopt-solver-mip"]
    wingopt_solver_cp["wingopt-solver-cp"]
    wingopt_solver_ls["wingopt-solver-ls"]
    wingopt_cli["wingopt-cli"]
    wingopt_py["wingopt-py"]
    wingopt_cli --> wingopt_formats
    wingopt_cli --> wingopt_ir
    wingopt_cli --> wingopt_solver_api
    wingopt_cli --> wingopt_solver_cp
    wingopt_cli --> wingopt_solver_lp
    wingopt_cli --> wingopt_solver_ls
    wingopt_cli --> wingopt_solver_mip
    wingopt_cli --> wingopt_verify
    wingopt_formats --> wingopt_ir
    wingopt_modeler --> wingopt_ir
    wingopt_py --> wingopt_formats
    wingopt_py --> wingopt_ir
    wingopt_py --> wingopt_modeler
    wingopt_py --> wingopt_solver_api
    wingopt_py --> wingopt_solver_cp
    wingopt_py --> wingopt_solver_lp
    wingopt_py --> wingopt_solver_ls
    wingopt_py --> wingopt_solver_mip
    wingopt_py --> wingopt_verify
    wingopt_solver_api --> wingopt_ir
    wingopt_solver_cp --> wingopt_ir
    wingopt_solver_cp --> wingopt_solver_api
    wingopt_solver_lp --> wingopt_ir
    wingopt_solver_lp --> wingopt_solver_api
    wingopt_solver_ls --> wingopt_ir
    wingopt_solver_ls --> wingopt_solver_api
    wingopt_solver_mip --> wingopt_ir
    wingopt_solver_mip --> wingopt_solver_api
    wingopt_solver_mip --> wingopt_solver_lp
    wingopt_verify --> wingopt_ir
```

<!-- wingopt:generated dependency-graph end -->

この図の読み方:矢印は通常の依存(`[dependencies]`)です。CLI と Python バインディングだけが多くのクレートに矢印を出しています。

## 将来構成

| 置き場所 | 内容 |
| --- | --- |
| `crates/shared/reformulate/` | モデルの変形(高水準制約の線形化など) |
| `crates/solver/linalg/` | 疎行列・LU 分解などの線形代数 |
| `crates/solver/orchestrator/` | LNS・ポートフォリオなどエンジンの組み合わせ。CLI と Python に重複している求解の手順もここにまとめる |
| `bindings/c/` | C バインディング(unsafe を許す唯一の場所) |
