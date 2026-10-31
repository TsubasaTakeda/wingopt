# bindings/python の注意

構成は README.md を参照。ここでは AI が間違えやすい点だけを書く。

- 式の構築は Rust に委譲する。Python 側で項ごとのオブジェクトを作らない(変数 ID と係数の列で渡す)。
- 公開 API(src/*.rs の pyclass・pyfunction)を変えたら、同じ変更で wingopt/_core.pyi も更新する。
- 型チェックは mypy strict、lint と format は ruff。TypeVar に I / O を使わない(E741)。In / Out を使う。
- 求解の手順(src/run.rs)は apps/cli/src/run.rs と同じ内容。片方を変えたらもう片方も揃える。
- 例題・サンプル(examples/)は意味の分かる問題(輸送・生産・栄養など)にし、docstring に数式の定式化と各記号の意味を書く。
  式は演算子(@・連鎖比較)で数式とほぼ同じ形に書く。係数が乱数だけの問題は、方式の突き合わせテストに限る。
- 連鎖比較は `assert` の中に書かない(pytest の書き換えで真偽値を取られる)。変数に入れてから確かめる。
