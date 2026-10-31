# 0002: 完全ローカル(通信なし)方針と、その検査方法

- 状態:採用
- 日付:2026-10-31

## 背景

最適化モデルには業務上の機密が含まれる。配布物が通信しうると、利用者は安心して使えない。

## 決定

配布物(全クレート・Python パッケージ・CLI)は実行時に通信しない。テレメトリと更新チェックも入れない。開発時の依存取得だけ通信を許す。ドキュメントも外部 CDN を使わない。

| 検査 | 方法 |
| --- | --- |
| 禁止クレート | cargo-deny の bans(reqwest・hyper・tokio など) |
| 取得元 | cargo-deny の sources(crates.io 以外と git を拒否) |
| I/O の位置 | shared・solver・formats の clippy.toml |
| 通信なしのテスト | `just netless-test`(Linux のネットワーク名前空間) |
| 通信なしのビルド | `just offline-build` |
| ドキュメント | ヘッドレスブラウザで外部リクエストが無いことを確認 |

## 結果

依存の追加は確認制にし、ネットワーク系は deny.toml で機械的に拒否する。netless-test は Linux 以外ではスキップを表示するため、Linux の CI で担保する。
