# crates

ライブラリクレートの置き場所です。モデラーとソルバーは互いに依存せず、どちらも IR(shared)とファイル形式(formats)にだけ依存してよい、という規則で分けています。

```mermaid
flowchart LR
    modeler["modeler/"] --> shared["shared/<br/>IR・検証器"]
    solver["solver/"] --> shared
    formats["formats/"] --> shared
```

この図の読み方:矢印は「依存してよい」向きです。modeler と solver の間には矢印がありません(互いに依存しない)。

| ファイル/サブディレクトリ | 役割 |
| --- | --- |
| `shared/` | 共通基盤(IR・検証器)。内部依存なし・I/O なし |
| `formats/` | IR コンテナと各ファイル形式の符号化 |
| `modeler/` | モデル構築 API(ModelBuilder) |
| `solver/` | ソルバーのポートとエンジン |

規則の正本は [`.config/architecture.toml`](../.config/architecture.toml) で、`just arch-check` が検査します。
