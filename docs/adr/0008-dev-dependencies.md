# 0008: 開発用依存の追加と、ライセンス例外

- 状態:採用
- 日付:2026-10-31

## 背景

初期構築で、指示書の想定に無い依存が 3 つ必要になった。いずれも確認を取って決めた。

## 決定

| 依存 | 使う場所 | 理由 |
| --- | --- | --- |
| `toml`(crate) | tools/xtask のみ | `.config/architecture.toml` を型付きで読む |
| `@mermaid-js/mermaid-cli`、`puppeteer`(npm) | docs/slides のみ | スライドの図の SVG 化、Mermaid 図の変換検査、生成 HTML の外部リクエスト検査 |
| `target-lexicon` のライセンス例外 | deny.toml | PyO3 のビルド時依存(Apache-2.0 WITH LLVM-exception)。配布物にはリンクされない |

ブラウザは npm で取得せず、ローカルの Chrome / Edge / Chromium を使う。

## 結果

いずれも配布物には含まれない。ライセンス例外はこのクレートだけに限り、許可リスト全体は広げない。
