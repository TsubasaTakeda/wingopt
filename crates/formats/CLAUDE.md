# crates/formats の注意

構成と依存は README.md を参照。ここでは AI が間違えやすい点だけを書く。

- ファイルシステムに触れない。std::io::Read / Write だけを受け取る(ファイルは合成ルートが開く)。
- 未知の ID・破損データ・サイズ超過は必ずエラーにし、panic させない(添字アクセスは長さを確かめてから)。
- 後方互換を壊さない。既存の ID の意味を変えず、golden ファイル(tests/golden/)を編集・削除しない。
- ID の列挙は src/ids.rs の 1 か所だけ。追加したら docs/book/src/ir/container.md の表も更新する。
