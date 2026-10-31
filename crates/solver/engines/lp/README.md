# wingopt-solver-lp

LP エンジンです。上下限付き変数の改訂単体法(主単体法・2 段階)で解きます。工夫を入れていない最も単純な形で、入る変数・出る変数は Bland の規則で選びます。ID は `wingopt.lp`。

- 依存してよい先:wingopt-ir、wingopt-solver-api。
- 依存してはいけない先:他のエンジン・modeler・formats・verify・apps・bindings。

```mermaid
flowchart LR
    model["Model"] --> sf["standard_form.rs<br/>A x − s = 0"] --> loop["simplex.rs<br/>第 1 段階 → 第 2 段階"]
    loop --> pricing["pricing.rs<br/>入る変数"] --> ratio["ratio.rs<br/>比の検定"] --> basis["basis.rs<br/>B⁻¹ の更新"] --> loop
    loop --> solver["solver.rs<br/>SolveOutcome"]
```

この図の読み方:標準形を作り、「入る変数 → 比の検定 → 基底の更新」を改善が無くなるまで繰り返します。アルゴリズムの説明は [docs/book/src/techniques/lp/simplex.md](../../../../docs/book/src/techniques/lp/simplex.md) にあります。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/factory.rs` | ファクトリ(ID `wingopt.lp`) |
| `src/params.rs` | パラメータの宣言(`lp.presolve`、計画中) |
| `src/solver.rs` | Solver の実装(標準形 → 単体法 → 結果とイベント) |
| `src/standard_form.rs` | IR から標準形(スラック付き・全変数に上下限)を作る |
| `src/simplex.rs` | 単体法の反復(2 段階) |
| `src/pricing.rs` | 入る変数の選択(Bland の規則) |
| `src/ratio.rs` | 比の検定(出る変数と歩幅) |
| `src/basis.rs` | 基底と密な基底逆行列の更新 |
| `src/tolerance.rs` | 許容誤差と反復の上限 |
| `tests/simplex.rs` | 手計算できる LP での求解のテスト |
| `tests/factory.rs` | ファクトリ・パラメータ・Capability のテスト |
