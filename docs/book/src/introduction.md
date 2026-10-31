# はじめに

wingopt は、Rust で 0 から自作する最適化モデラー・ソルバーです。モデラーとソルバーは IR(中間表現)を契約として分離し、Python などからはバインディング経由で使います。現在は LP エンジン(単体法の最も単純な形)まで実装しています。

```mermaid
flowchart LR
    py["Python パッケージ<br/>wingopt"] --> modeler["モデラー"]
    cli["CLI wingopt"] --> formats["ファイル形式"]
    modeler --> ir[("IR")]
    formats --> ir
    py --> solver["ソルバー<br/>(エンジン)"]
    cli --> solver
    solver --> ir
    py --> verify["検証器"]
    cli --> verify
    verify --> ir
```

この図の読み方:モデラーとソルバーは互いを知らず、どちらも IR だけに依存します。両者をつなぐのは CLI と Python バインディング(合成ルート)です。

## 目的と立ち位置

- **0 から積み上げる**:外部の最適化ソルバーのコードを流用・移植せず、アルゴリズムを自分で実装して理解する。
- **完全ローカル**:配布物は実行時に通信しない([セキュリティモデル](security.md))。
- **読みやすさ優先**:1 ファイル 1 責務、図で説明する、用語を[用語集](glossary.md)に揃える。

## 実装ロードマップ

```mermaid
flowchart LR
    lp["LP<br/>単体法"] --> mip["MIP<br/>分枝限定法"] --> cp["CP<br/>制約伝播"] --> ls["局所探索"] --> portfolio["統合<br/>LNS・ポートフォリオ"]
```

この図の読み方:左から順に実装します。後のエンジンは前のエンジンを部品として使います(MIP は LP 緩和を、LNS は MIP・CP を使う)。
