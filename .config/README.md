# .config

ツール設定の置き場所です。justfile から各ツールに設定ファイルのパスを渡します。

| ファイル | 役割 |
| --- | --- |
| `mise.toml` | Rust(cargo を含む)と全ツールのバージョン固定 |
| `architecture.toml` | 層と許可される依存(`just arch-check`) |
| `deny.toml` | 依存のライセンス・禁止クレート・脆弱性・取得元(`just deny`) |
| `nextest.toml` | cargo-nextest(`just test`) |
| `typos.toml` | スペルチェック(`just typos`) |
| `markdownlint.yaml` | Markdown lint(`just markdownlint`) |
