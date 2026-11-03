# wingopt-modeler

IR モデルを組み立てる API(`ModelBuilder`)です。名前の重複や未登録の目的項名は `build()` でまとめて検査します。

- 依存してよい先:wingopt-ir。
- 依存してはいけない先:solver・formats・apps・bindings。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/builder.rs` | ModelBuilder(列指向の IR を組み立てる) |
| `src/global.rs` | 大域制約・論理制約・スケジューリングを足すメソッド(式を補助の変数に直す) |
| `src/expr.rs` | 組み立て用の線形式 LinearExpr(定数項付き) |
| `src/error.rs` | モデル構築のエラー |
| `tests/builder.rs` | 構築とエラーケースのテスト |
| `tests/global.rs` | 補助の変数への書き換え・定数の element・引数の検査のテスト |
