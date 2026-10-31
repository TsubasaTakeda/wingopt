# wingopt-solver-lp

LP エンジンです。現在はアルゴリズムを持たず、`solve` は `Status::Error` と「未実装」を返すスタブです。ID は `wingopt.lp`。

- 依存してよい先:wingopt-ir、wingopt-solver-api。
- 依存してはいけない先:他のエンジン・modeler・formats・verify・apps・bindings。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/factory.rs` | ファクトリ(ID `wingopt.lp`) |
| `src/params.rs` | パラメータの宣言(`lp.presolve`) |
| `src/solver.rs` | スタブのソルバー |
| `tests/stub.rs` | スタブの動作のテスト |
