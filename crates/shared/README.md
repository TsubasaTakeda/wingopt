# crates/shared

全層が使う共通基盤です。ワークスペース内の他クレートに依存せず、I/O と標準出力を行いません。

- 依存してよい先:shared 内のクレートどうし(verify → ir)だけ。
- 依存してはいけない先:formats・modeler・solver・apps・bindings。

| ファイル/サブディレクトリ | 役割 |
| --- | --- |
| `clippy.toml` | 配下の全クレートで I/O 系 API と出力マクロを禁止する |
| `CLAUDE.md` | この層で AI が間違えやすい点 |
| `ir/` | wingopt-ir:モデラーとソルバーの契約となる IR の型 |
| `verify/` | wingopt-verify:解が IR を満たすかを評価する検証器 |

将来は `reformulate/`(モデルの変形)をここに置く予定です。
