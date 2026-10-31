# wingopt-solver-mip

MIP エンジンです。整数・0-1 変数を含む線形の問題を、深さ優先の分枝限定法(ベース)で解きます。各ノードの LP 緩和は wingopt-solver-lp の `solve_lp` を IR を経由せずに呼んで、最初から解き直します(ADR 0011)。ID は `wingopt.mip`。パラメータはまだありません。

- 依存してよい先:wingopt-ir、wingopt-solver-api、wingopt-solver-lp(LP 緩和のため)。
- 依存してはいけない先:他のエンジン・modeler・formats・verify・apps・bindings。

```mermaid
flowchart LR
    model["Model"] --> data["LpData::from_model<br/>(根で 1 回)"]
    data --> search["branch.rs<br/>深さ優先の探索"]
    search -- "ノードの上下限" --> lp["wingopt-solver-lp<br/>solve_lp"]
    lp -- "緩和の解と値" --> search
    search --> solver["solver.rs<br/>SolveOutcome・イベント"]
```

この図の読み方:IR は根で 1 回だけ `LpData` にし、探索は上下限だけを書き換えて LP を解き直します。結果は `solver.rs` が `SolveOutcome` にします。アルゴリズムの説明は [docs/book/src/techniques/mip/branch-and-bound.md](../../../../docs/book/src/techniques/mip/branch-and-bound.md) にあります。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/solver.rs` | ファクトリ(ID `wingopt.mip`)と Solver の実装(IR → 探索 → 結果とイベント) |
| `src/branch.rs` | 分枝限定法の探索(ノード・分枝・枝刈り・暫定解) |
| `src/tolerance.rs` | 整数性と枝刈りの許容誤差 |
| `tests/conformance.rs` | 手計算できる問題集・イベント・中断・Capability のテスト |
| `tests/random.rs` | 生成した小さな整数計画を全列挙と突き合わせるテスト |
