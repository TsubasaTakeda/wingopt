# bindings/python の注意

構成は README.md を参照。ここでは AI が間違えやすい点だけを書く。

- 式の構築は Rust に委譲する。Python 側で項ごとのオブジェクトを作らない(変数 ID と係数の列で渡す)。
- 公開 API(src/*.rs の pyclass・pyfunction)を変えたら、同じ変更で wingopt/_core.pyi も更新する。
- 型チェックは mypy strict、lint と format は ruff。TypeVar に I / O を使わない(E741)。In / Out を使う。
- 求解の手順(src/run.rs)は apps/cli/src/run.rs と同じ内容。片方を変えたらもう片方も揃える。
