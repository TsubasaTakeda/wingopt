# .claude

Claude Code の設定です。`settings.json` はコミットし、個人設定(`settings.local.json`)は .gitignore で除外しています。

| ファイル | 役割 |
| --- | --- |
| `settings.json` | 権限(許可・確認・拒否)とフック |
| `hooks/file-path.sh` | フックの入力 JSON から編集対象のパスを取り出す |
| `hooks/guard-generated.sh` | 編集前:生成ファイル・golden ファイルへの編集を止める |
| `hooks/format.sh` | 編集後:Rust は rustfmt、Python は ruff format で整形する |
| `hooks/check-fast.sh` | 終了時:`just check-fast` を実行し、失敗したら続けて直させる |
| `skills/add-parameter/SKILL.md` | パラメータ追加の手順 |
| `skills/add-crate/SKILL.md` | クレート追加の手順 |
| `skills/change-ir-schema/SKILL.md` | IR スキーマ変更の手順 |
| `skills/write-adr/SKILL.md` | ADR の書き方 |
| `agents/architecture-reviewer.md` | 依存方向・層の責務・API 互換・用語のレビュー(読み取り専用) |
| `agents/numerics-reviewer.md` | 許容誤差・NaN・再現性のレビュー(読み取り専用) |

フックのスクリプトは bash で書き、macOS・Linux・Windows(Git Bash)で動きます。
