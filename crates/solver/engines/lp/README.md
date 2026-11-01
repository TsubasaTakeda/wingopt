# wingopt-solver-lp

LP エンジンです。単体法(上下限付き変数の改訂単体法)と内点法(アフィンスケーリング法・主双対パス追跡法・Mehrotra の予測子・修正子法)を、パラメータ `lp.algorithm`・`lp.simplex.pricing`・`lp.ipm.method` で切り替えて解きます。どれも工夫を入れない最も単純な形から始め、ベースと発展形を比べられるようにしています。ID は `wingopt.lp`。

- 依存してよい先:wingopt-ir、wingopt-solver-api。
- 依存してはいけない先:他のエンジン・modeler・formats・verify・apps・bindings。

```mermaid
flowchart LR
    model["Model"] --> sf["standard_form.rs<br/>A x − s = 0"]
    sf --> select{"solver.rs<br/>lp.algorithm"}
    select -- simplex --> simplex["simplex/<br/>2 段階・Bland / Dantzig"]
    select -- ipm --> form["ipm/form.rs<br/>Mz = b, z ≥ 0"] --> method{"lp.ipm.method"}
    method --> affine["ipm/affine.rs"]
    method --> path["ipm/path.rs"]
    method --> mehrotra["ipm/mehrotra.rs"]
    simplex --> run["run.rs<br/>Outcome・Run"]
    affine --> run
    path --> run
    mehrotra --> run
```

この図の読み方:標準形は全方式で共有し、パラメータで方式を選びます。結果は共通の `Run` で返し、`solver.rs` が `SolveOutcome` にします。アルゴリズムの説明は [docs/book/src/techniques/lp/](../../../../docs/book/src/techniques/lp/) にあります。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/params.rs` | パラメータの宣言と解釈(`LpConfig`。auto の解決もここ) |
| `src/solver.rs` | ファクトリ(ID `wingopt.lp`)と Solver の実装(IR → `LpData` → `solve_lp` → 結果とイベント) |
| `src/standard_form.rs` | `LpData` から標準形(スラック付き・全変数に上下限)を作る |
| `src/problem.rs` | LP のメモリ上の形 `LpData`(IR から作る。MIP からも直接使う) |
| `src/run.rs` | LP を解く入口 `solve_lp`(presolve → 標準形 → アルゴリズム → postsolve)と共通の結末・止める条件 |
| `src/presolve/mod.rs` | presolve の 4 つの規則と繰り返し |
| `src/presolve/postsolve.rs` | 縮小した LP の解を元の変数へ戻す |
| `src/tolerance.rs` | 許容誤差と反復の上限 |
| `src/simplex/mod.rs` | 単体法の反復(2 段階) |
| `src/simplex/pricing.rs` | 入る変数の選択(Bland・Dantzig の規則) |
| `src/simplex/ratio.rs` | 比の検定(出る変数と歩幅) |
| `src/simplex/basis.rs` | 基底と密な基底逆行列の更新 |
| `src/ipm/mod.rs` | 内点法の入口と共通の小さな計算 |
| `src/ipm/form.rs` | 内点法の形 `Mz = b, z ≥ 0` への変換と戻し |
| `src/ipm/affine.rs` | アフィンスケーリング法(2 段階、丸め誤差の補正) |
| `src/ipm/primal_dual.rs` | 主双対法の共通部品(残差・停止・Newton 方向・歩幅) |
| `src/ipm/path.rs` | 主双対パス追跡法(σ 固定) |
| `src/ipm/mehrotra.rs` | Mehrotra の予測子・修正子法 |
| `src/ipm/cholesky.rs` | 密な Cholesky 分解と解法 |
| `tests/conformance.rs` | 共通の問題集を全方式で解くテスト |
| `tests/random.rs` | 生成した LP で全方式の結果を突き合わせるテスト |
| `tests/factory.rs` | ファクトリ・パラメータ・Capability のテスト |
