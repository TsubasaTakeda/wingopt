# wingopt-xtask

開発用タスクです。justfile から `cargo run -p wingopt-xtask -- <タスク>` で呼びます。wingopt の他クレートには依存せず、パラメータ情報は `wingopt params` の出力から得ます。

| タスク | 内容 | just レシピ |
| --- | --- | --- |
| `arch-check` | `.config/architecture.toml` と cargo metadata の照合。`--graph` で依存グラフを Mermaid 出力 | `arch-check` |
| `size-check` | 行数・要素数・曖昧な名前・先頭の説明・README の表 | `size-check` |
| `gen-docs` | パラメータ一覧ページと依存グラフの生成 | `gen-docs` |
| `docs-check` | 生成ファイルの鮮度・パラメータ参照の実在・解説ページの有無 | `docs-check` |
| `mdbook-param-table` | mdBook プリプロセッサ(パラメータの表を差し込む) | `docs-build` から |

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/main.rs` | サブコマンドの振り分け |
| `src/files.rs` | ルートの場所と検査対象のファイル一覧 |
| `src/arch.rs` | 依存ルールの検査と依存グラフ |
| `src/size.rs` | 行数・要素数・名前の検査(先頭の説明と README も呼ぶ) |
| `src/headers.rs` | ソースファイル先頭の説明の検査 |
| `src/readme.rs` | README の表の検査 |
| `src/params.rs` | `wingopt params` の出力の取得 |
| `src/gen_docs.rs` | 生成ファイルの更新 |
| `src/docs_check.rs` | ドキュメントの整合性の検査 |
| `src/param_table.rs` | mdBook プリプロセッサ |

README の表の規則:各ファイルは、最も近い祖先ディレクトリの README.md に、そこからの相対パスで載せます。`docs/book/src`(SUMMARY.md が目次)と `.github`(README.md を置くと GitHub のトップ表示が置き換わる)は対象外です。

要素数の警告(1 ディレクトリ 10 要素超)は、構成が固定のルート直下と、連番で増え続ける `docs/adr` を対象外にしています。
