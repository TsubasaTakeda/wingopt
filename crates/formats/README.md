# wingopt-formats

IR のファイル形式を扱います。ファイルシステムには触れず、`std::io::Read` / `Write` だけを使います(ファイルを開くのは合成ルート)。

- 依存してよい先:wingopt-ir。
- 依存してはいけない先:modeler・solver・apps・bindings。

```mermaid
flowchart LR
    bytes["入力バイト列"] --> limit["サイズ上限"] --> table["セクション表<br/>(CRC32・未知 ID・展開後サイズ)"] --> crc["セクションの CRC32"] --> inflate["展開"] --> decode["列の復号"] --> validate["Model::validate"]
```

この図の読み方:`.wopt`(コンテナ v2)の読み込みは左から順に検査し、どこかで失敗したらエラーを返します(panic しない)。コンテナ版 1 は `v1.rs` で読み、IR v3 に変換します。IR スキーマ版 2 のファイルは、版 3 の表を空にして読みます。

| ファイル/サブディレクトリ | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `clippy.toml` | ファイル・ネットワーク・プロセス操作と出力マクロを禁止する |
| `CLAUDE.md` | この層で AI が間違えやすい点 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/container.rs` | ネイティブ形式 `.wopt` のコンテナ v2 の読み書き |
| `src/sections/mod.rs` | IR の表とセクションの対応:符号化(列 ID と列ごとの前処理の選び方) |
| `src/sections/decode.rs` | セクションの復号(表を読み、`Model` を組み立て直す) |
| `src/sections/global.rs` | IR スキーマ版 3 で足したセクション(指示制約・大域制約・スケジューリング)の列 ID と列指向の符号化・復号 |
| `src/sections/global_json.rs` | 同じセクションの JSON の符号化・復号 |
| `src/columnar/mod.rs` | 符号化 `columnar`:列の並びの書き出しと読み込み、バイトの並べ替え |
| `src/columnar/codec.rs` | 列の前処理(差分+可変長整数・ランレングス) |
| `src/columnar/reader.rs` | バイト列の読み取り役(範囲外はエラー) |
| `src/v1.rs` | 旧版(コンテナ版 1・IR スキーマ版 1)の読み込みと IR v3 への変換 |
| `src/ids.rs` | セクション種別・符号化 ID・圧縮 ID・前処理 ID・フラグの一覧(唯一の定義) |
| `src/crc32.rs` | CRC32 の自前実装 |
| `src/json.rs` | テキスト形式 `.wopt.json` の読み書き(版 1・2 の JSON も読む) |
| `src/limits.rs` | 読み込みのサイズ上限(入力全体と、展開後のセクション・列) |
| `src/error.rs` | 読み書きのエラー |
| `tests/roundtrip.rs` | 往復と golden ファイルのテスト |
| `tests/errors.rs` | 破損データ・未知 ID・未知セクション・展開後サイズ・サイズ超過のテスト |
| `tests/golden/v1/small.wopt` | golden(IR v1、ネイティブ形式)。手で編集しない |
| `tests/golden/v1/small.wopt.json` | golden(IR v1、テキスト形式)。手で編集しない |
| `tests/golden/v2/small.wopt` | golden(IR v2、ネイティブ形式)。手で編集しない |
| `tests/golden/v2/small.wopt.json` | golden(IR v2、テキスト形式)。手で編集しない |
| `tests/golden/v3/small.wopt` | golden(IR v3、ネイティブ形式)。手で編集しない |
| `tests/golden/v3/small.wopt.json` | golden(IR v3、テキスト形式)。手で編集しない |
| `tests/golden/v3/cp.wopt` | golden(IR v3、版 3 の表を全て使うモデル、ネイティブ形式)。手で編集しない |
| `tests/golden/v3/cp.wopt.json` | golden(IR v3、同じモデルのテキスト形式)。手で編集しない |

golden ファイルは `wingopt ir convert` で作りました(v2 は v1 の golden を、v3 の small は v2 の golden を変換して作成。v3 の cp はテストの `cp_model` を JSON に書いてから変換)。スキーマを変えるときは旧版を消さずに新しい版のディレクトリを足します(skill: change-ir-schema)。将来の MPS / LP / FlatZinc は `src/mps.rs` のように形式ごとに 1 ファイルで追加します。
