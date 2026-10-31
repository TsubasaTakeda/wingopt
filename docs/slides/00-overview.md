---
marp: true
paginate: true
---

# wingopt

Rust で 0 から自作する最適化モデラー・ソルバー

- モデラーとソルバーは IR を契約として分離する
- Python からはバインディング経由で使う
- 完全ローカル(実行時に通信しない)

---

## アーキテクチャ

```mermaid
flowchart LR
    py["Python"] --> modeler["モデラー"]
    modeler --> ir[("IR")]
    py --> solver["ソルバー"]
    solver --> ir
    py --> verify["検証器"]
    verify --> ir
```

モデラーとソルバーは互いを知らず、IR だけに依存する

---

## 実装ロードマップ

```mermaid
flowchart LR
    lp["LP"] --> mip["MIP"] --> cp["CP"] --> ls["局所探索"] --> portfolio["統合"]
```

現在は骨格のみ(LP エンジンは「未実装」を返すスタブ)

---

## 開発の進め方

- `mise install` で全ツールが揃う
- `just check-fast` で日常の確認、`just ci` で全検査
- 構造・流れ・状態は Mermaid 図で示す
