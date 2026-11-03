# wingopt-solver-ls

局所探索エンジンです。整数・0-1 変数と、線形制約・大域制約・論理制約・スケジューリングの制約を、制約ごとの違反量の重み付きの和を減らす局所探索で解きます(ADR 0026)。違反している制約の変数を、値の変更か 2 つの値の入れ替えで動かし、局所最小では違反している制約の重みを増やします(`ls.weighting`)。最適性は証明せず、反復回数の上限(`ls.iterations`)か時間制限で止まります。ID は `wingopt.ls`。

- 依存してよい先:wingopt-ir、wingopt-solver-api(テストだけ wingopt-verify。返した解の判定に使う)。
- 依存してはいけない先:他のエンジン・modeler・formats・apps・bindings。

```mermaid
flowchart LR
    model["Model"] --> compile["compile.rs<br/>制約・決まる変数・目的"]
    compile --> search["search.rs<br/>制約を選び、最良の手"]
    search -- "手" --> state["state.rs<br/>値・違反量・重み・タブー"]
    state -- "変化 ΔF" --> search
    state --> violation["violation.rs<br/>制約ごとの違反量"]
    search --> solver["solver.rs<br/>SolveOutcome・イベント"]
```

この図の読み方:探索は手を `state.rs` に評価させ、最良の手を打ちます。`state.rs` は動かした変数を含む制約だけの違反量を計算し直します。アルゴリズムの説明は [docs/book/src/techniques/ls/local-search.md](../../../../docs/book/src/techniques/ls/local-search.md) にあります。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/params.rs` | パラメータの宣言と解釈(`LsConfig`) |
| `src/solver.rs` | ファクトリ(ID `wingopt.ls`)と Solver の実装(IR → 探索 → 結果とイベント) |
| `src/compile.rs` | IR を制約と最小化の向きの目的(目的の下界を含む)にする |
| `src/defined.rs` | 決まる変数(線形の等式・2 列の table の表引き)を見つける |
| `src/violation.rs` | 制約と違反量 |
| `src/state.rs` | 探索の状態(値・違反量・重み・違反している制約の集まり・タブー)と手の評価・打ち方 |
| `src/incremental.rs` | 違反量の差分の計算(`all_different` の値ごとの数・線形制約の値) |
| `src/counts.rs` | `all_different` の値ごとの数と、値を 1 つ変えたときの違反量の変化 |
| `src/search.rs` | 1 反復(制約の選び方・値の変更と入れ替え・局所最小・暫定解) |
| `src/rng.rs` | 再現できる擬似乱数(xorshift64) |
| `src/num.rs` | 整数の値と `f64` の変換 |
| `src/tolerance.rs` | 無限の上下限の切り方・違反とみなす量・候補の値の数・タブーの長さ |
| `tests/search.rs` | クイーン・割当・スケジューリング・全ての種類の制約と、再現性・上限・パラメータの効果のテスト |
