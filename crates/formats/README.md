# wingopt-formats

IR のファイル形式を扱います。ファイルシステムには触れず、`std::io::Read` / `Write` だけを使います(ファイルを開くのは合成ルート)。

- 依存してよい先:wingopt-ir。
- 依存してはいけない先:modeler・solver・apps・bindings。

```mermaid
flowchart LR
    bytes["入力バイト列"] --> limit["サイズ上限"] --> header["ヘッダ検査"] --> table["セクション表<br/>(未知 ID はエラー)"] --> crc["CRC32 照合"] --> decode["JSON 復号"] --> validate["Model::validate"]
```

この図の読み方:`.wopt` の読み込みは左から順に検査し、どこかで失敗したらエラーを返します(panic しない)。

| ファイル/サブディレクトリ | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `clippy.toml` | ファイル・ネットワーク・プロセス操作と出力マクロを禁止する |
| `CLAUDE.md` | この層で AI が間違えやすい点 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/container.rs` | ネイティブ形式 `.wopt` のコンテナの読み書き |
| `src/ids.rs` | セクション種別・符号化 ID・圧縮 ID の一覧(唯一の定義) |
| `src/crc32.rs` | CRC32 の自前実装 |
| `src/json.rs` | テキスト形式 `.wopt.json` の読み書き |
| `src/limits.rs` | 読み込みのサイズ上限 |
| `src/error.rs` | 読み書きのエラー |
| `tests/roundtrip.rs` | 往復と golden ファイルのテスト |
| `tests/errors.rs` | 破損データ・未知 ID・サイズ超過のテスト |
| `tests/golden/v1/small.wopt` | golden(ネイティブ形式)。手で編集しない |
| `tests/golden/v1/small.wopt.json` | golden(テキスト形式)。手で編集しない |

golden ファイルは `wingopt ir convert` で作りました。スキーマを変えるときは旧版を消さずに新しい版のディレクトリを足します(skill: change-ir-schema)。将来の MPS / LP / FlatZinc は `src/mps.rs` のように形式ごとに 1 ファイルで追加します。
