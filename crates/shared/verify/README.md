# wingopt-verify

解が IR モデルを満たすか(変数の上下限・整数性・線形制約)を、無効グループを含む全グループについて評価する検証器です。ソルバーの内側では使わず、合成ルート(CLI・Python)から呼びます。

- 依存してよい先:wingopt-ir。
- 依存してはいけない先:formats・modeler・solver・apps・bindings。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/check.rs` | 検証の本体 `check` |
| `src/global.rs` | 線形以外の制約(大域制約・論理制約・スケジューリング)の検証 |
| `src/report.rs` | 検証結果(違反と検証時間) |
| `src/tolerance.rs` | 許容誤差 |
| `tests/check.rs` | 手計算できるモデルでのテスト |
| `tests/global.rs` | 線形以外の制約の違反と違反量のテスト |

検証モード(off / final / all)の使い分けは [docs/book/src/python/config-and-log.md](../../../docs/book/src/python/config-and-log.md) を参照してください。
