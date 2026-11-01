---
name: add-parameter
description: エンジンにパラメータを追加するときの手順(ParamSpec の登録・解説ページ・効果テスト・ドキュメント生成)。パラメータを足す・変えるときに使う。
---

# パラメータの追加

パラメータの唯一の情報源は各エンジンの `ParamSpec` です。ドキュメントの一覧は生成するので手で書きません。

## 手順

1. `crates/solver/engines/<エンジン>/src/params.rs` の `PARAMS` に `ParamSpec` を足す。ID は `エンジン名.パラメータ名`。特定のアルゴリズムにだけ効くものは `エンジン名.アルゴリズム名.パラメータ名`(例:`lp.simplex.pricing`、`lp.ipm.method`)。`since` は現在の版、`stability` は通常 `Planned` から始める。
2. 解説ページを `docs/book/src/techniques/<エンジン>/<名前>.md` に作り、`<!-- wingopt:param ID -->` を行単独で書く。`docs/book/src/SUMMARY.md` と `techniques/README.md` の表にも載せる。
3. `stability` が `Planned` 以外なら、パラメータを変えると結果や作業量が変わることを確かめる効果テストを、エンジンの `tests/` に足す。
4. `just gen-docs` でパラメータ一覧を更新する。
5. `just docs-check` と `just check-fast` を通す。

## 確認すべきファイル

- `crates/solver/engines/<エンジン>/src/params.rs`、`tests/`
- `docs/book/src/techniques/`、`docs/book/src/SUMMARY.md`
- `docs/book/src/reference/parameters.md`(生成ファイル。差分だけ確認する)

## 完了条件

- `just docs-check` が成功し、新しいパラメータが一覧と解説ページの表に出ている。
- `Planned` 以外なら効果テストがある。
