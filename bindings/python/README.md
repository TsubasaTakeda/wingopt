# bindings/python

Python パッケージ `wingopt` と、そのネイティブモジュール `wingopt._core`(Rust の wingopt-py)です。Python 固有の設定はすべてこのディレクトリに閉じ込めています。

- 依存してよい先:すべての wingopt クレート(合成ルート)。
- 対応 Python:3.10 以上(abi3 の wheel を 1 つだけ作る)。開発環境の版は `.python-version` で固定。

```mermaid
flowchart LR
    user["利用者の定式化<br/>Formulation"] --> model["model.py<br/>Model"] --> core["_core<br/>(Rust)"]
    solve["solve.py"] --> backend["backend.py"] --> core
    core --> log["log.py<br/>Log 変換と Log"]
```

この図の読み方:式の構築と求解・検証は Rust 側(`_core`)が行い、Python 側は定式化の組み立てと Log 変換だけを担当します。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | wingopt-py(PyO3、abi3、ネイティブモジュール名 `wingopt._core`) |
| `pyproject.toml` | maturin のビルド設定と ruff・mypy・pytest の設定 |
| `uv.lock` | 開発用依存の固定 |
| `.python-version` | 開発環境の Python の版(uv が読む) |
| `CLAUDE.md` | この層で AI が間違えやすい点 |
| `src/lib.rs` | ネイティブモジュールの定義 |
| `src/model.rs` | LinearExpr・IrModel |
| `src/builder.rs` | ModelBuilder(変数・グループ・線形制約・目的項と、大域制約・論理制約・スケジューリング) |
| `src/expr.rs` | 線形式の配列 ExprArray(和・定数倍・行列積・転置・総和・取り出し) |
| `src/solve.rs` | エンジン一覧・パラメータ検証・求解・検証の関数 |
| `src/run.rs` | 求解の手順(CLI の `run.rs` と同じ) |
| `src/verifying_observer.rs` | 検証モード `all` 用の Observer デコレータ |
| `src/params.rs` | Python の値 → パラメータ値の変換 |
| `src/errors.rs` | 例外(ConfigError など) |
| `wingopt/__init__.py` | 公開 API の再エクスポート |
| `wingopt/_core.pyi` | ネイティブモジュールの型スタブ |
| `wingopt/py.typed` | 型情報を持つパッケージであることの印 |
| `wingopt/config.py` | Config(値と名前の検証) |
| `wingopt/expr.py` | Expr(演算子で式を組み立て、比較で制約を作る) |
| `wingopt/linear_constraint.py` | Constraint と、連鎖比較(`0 <= x <= y <= 5`)をつなぐ仕組み |
| `wingopt/formulation.py` | Formulation 基底(Template Method)、`@constraint`、`@objective_term` |
| `wingopt/model.py` | Model(ネイティブの ModelBuilder を包む)、write / read |
| `wingopt/global_constraints.py` | Model に大域制約・論理制約・スケジューリングを足すメソッド(GlobalConstraintsMixin)、Not・Interval |
| `wingopt/backend.py` | Backend プロトコルと BackendFactory |
| `wingopt/log.py` | Status・Termination・LevelResult・Violation・Event・RunInfo・Log と、Log 変換の 3 段パイプライン・`@log_refiner` |
| `wingopt/solve.py` | `solve` と `verify` |
| `tests/toy.py` | toy 問題(生産計画 LP)の定式化 |
| `tests/test_model.py` | モデル構築とファイル入出力のテスト |
| `tests/test_solve.py` | 求解・Config 検証・検証モード・`@log_refiner` のテスト |
| `tests/test_expr.py` | 配列の式と制約のテスト(連鎖比較・行列の制約での求解を含む) |
| `tests/test_global.py` | 大域制約・論理制約・スケジューリングを組み立てて CP エンジンで解くテスト |
| `examples/lp_compare.py` | LP の全アルゴリズムを同じ問題で解いて比べる表(`just lp-compare`) |
| `examples/lp_problems.py` | `lp-compare` の例題(輸送問題・生産計画・栄養計画。数式を docstring に書く) |
| `examples/mip_compare.py` | MIP の全手法を同じ問題で解いて比べる表(`just mip-compare`) |
| `examples/mip_problems.py` | `mip-compare` の例題(ナップサック・施設配置・固定費付き生産計画。数式を docstring に書く) |
| `examples/compare_table.py` | 比較表の書式(列の幅を揃えた Markdown の表) |

使い方:`just py-dev`(開発インストール)、`just py-test`、`just py-lint`、`just py-build [出力先]`(リリースビルドの wheel を出力。既定は `target/wheels`)、`just lp-compare`・`just mip-compare`(手法の比較表)。
