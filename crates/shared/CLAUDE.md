# crates/shared の注意

構成と依存は README.md を参照。ここでは AI が間違えやすい点だけを書く。

- I/O と標準出力は禁止(clippy.toml)。println! や std::fs を使いたくなったら、合成ルート(apps/、bindings/)へ移す。
- 他の内部クレートに依存しない(verify → ir だけは可)。
- IR の型(フィールド・意味・serde の形)を変えるときは、着手前に確認を取り、skill: change-ir-schema に従う。
- ファイルから読んだモデルは必ず Model::validate を通る前提。新しい不変条件は validate にも足す。
