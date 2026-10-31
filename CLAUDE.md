# wingopt

Rust で 0 から自作する最適化モデラー・ソルバー。モデラーとソルバーは IR を契約として分離し、
Python 等からはバインディング経由で使う。当面はローカルのみで開発する(GitHub 未連携)。

## 絶対条件

- 完全ローカル:配布物は実行時に通信しない。ネットワーク・非同期ランタイム系の依存を追加しない。
- 依存方向:modeler と solver は相互に依存しない。shared は他の内部クレートに依存しない。
  ルールは .config/architecture.toml、検査は just arch-check。
- 外部の最適化ソルバーのコードを流用・移植しない(0 から積み上げる方針)。
- 依存の追加、クレートの追加、IR スキーマの変更は、着手前に確認を取る。
- ライセンスは未定。LICENSE ファイルや license フィールドを勝手に追加しない。

## 読みやすさとシンプルさ(最優先)

- 1 ファイル 1 責務。300 行を目安に分割し、500 行超は just size-check で失敗する。
- utils / common / helpers / misc のような曖昧な名前を使わない。階層は浅く保つ。
- 抽象化は 2 つ目の実装が必要になってから導入する。
- 説明は「結論 → 図 → 詳細」。構造・流れ・状態は Mermaid 図で示す。比較は表で示す。

## 整理してまとめる(必須)

- 全ソースファイルの先頭に、役割・主な内容・関連ファイルを 2〜4 行で書く。
- 全ディレクトリの README.md に「ファイル | 役割」の表を置き、ファイルの増減と同時に更新する。
  各ファイルは最も近い祖先の README.md に相対パスで載せる(規則は tools/xtask/README.md)。
- 作業の区切りごとに、変更ファイルと役割の表・Mermaid 図・判断理由をまとめて報告する。

## 規則を育てる

- ユーザーから指摘や好みを伝えられたら、その場の修正に加えて、この CLAUDE.md・下位の CLAUDE.md・
  スキルのうち適切な場所に規則として反映し、変更したことを報告する。

## 完了の定義

- just ci が通ること。日常の確認は just check-fast。
- 環境構築は mise install(Rust を含む全ツールを .config/mise.toml で固定)。
- Windows では just のレシピは pwsh で動く。長いコマンドは標準入力を閉じて(< /dev/null)実行する。

## 規則

- 生成ファイル(docs/book/src/reference/parameters.md など)と golden ファイルは手で編集しない。
- パラメータを追加するときは、レジストリ・解説ページ・効果テストを同時に追加する(skill: add-parameter)。
- lint を黙らせるための #[allow(...)] やテストの skip を入れない。必要なら理由をコメントに書き、報告する。
- 設計判断をしたら docs/adr/ に ADR を書く(skill: write-adr)。

## 参照先

- 用語:docs/glossary.md(用語はこれに従う)
- 構成と依存:docs/book/src/architecture.md
- IR とファイル形式:docs/book/src/ir/
- コマンド一覧:just(引数なしで一覧表示)
