# wingopt-cli

コマンドラインツール `wingopt` です。合成ルートとして、ファイルの読み書き・エンジンの選択・検証・結果の JSON 出力を担当します。

- 依存してよい先:すべての wingopt クレート。
- 依存してはいけない先:bindings・tools。

```mermaid
flowchart LR
    file["model_file.rs<br/>読み込み"] --> params["パラメータ検証"] --> cap["Capability 照合"] --> solve["solve"] --> verify["検証"] --> report["report.rs<br/>JSON 出力"]
```

この図の読み方:`wingopt solve` の処理の流れです(`run.rs`)。パラメータと Capability の誤りは求解前にエラーになります。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義(バイナリ名 `wingopt`) |
| `src/main.rs` | 引数解析とコマンドの振り分け |
| `src/solve_cmd.rs` | `wingopt solve` |
| `src/ir_cmd.rs` | `wingopt ir info` / `wingopt ir convert` |
| `src/params_cmd.rs` | `wingopt params`(パラメータ一覧の生成元) |
| `src/run.rs` | 求解の手順(検証と実行情報の組み立てを含む) |
| `src/verifying_observer.rs` | 検証モード `all` 用の Observer デコレータ |
| `src/report.rs` | 結果の JSON 形式 |
| `src/model_file.rs` | 拡張子によるモデルファイルの読み書き |
| `src/engines.rs` | 使えるエンジンの一覧 |
| `tests/cli.rs` | バイナリの結合テスト |

コマンドの詳細は [docs/book/src/reference/cli.md](../../docs/book/src/reference/cli.md) を参照してください。
