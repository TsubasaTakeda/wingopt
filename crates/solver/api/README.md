# wingopt-solver-api

ソルバーのポートです。エンジンは `SolverFactory` と `Solver` を実装し、パラメータを `ParamSpec` で宣言します。Log への変換は上位層の責務で、ここでは行いません。

- 依存してよい先:wingopt-ir。
- 依存してはいけない先:modeler・formats・verify・apps・bindings、各エンジン。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/solver.rs` | Solver・SolverFactory トレイトと SolveOutcome |
| `src/options.rs` | 求解オプション |
| `src/param.rs` | パラメータの宣言と値 |
| `src/registry.rs` | パラメータレジストリ(未知のキー・型違い・範囲外の検証) |
| `src/capability.rs` | Capability とモデルの照合 |
| `src/observer.rs` | Observer・NullObserver・RecordingObserver・StopToken |
| `src/error.rs` | 設定エラーと非対応エラー |
| `tests/registry.rs` | レジストリ・Capability・Observer のテスト |
