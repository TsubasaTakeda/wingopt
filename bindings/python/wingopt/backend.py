"""バックエンドのプロトコル Backend と、ID で作るレジストリ BackendFactory。

ネイティブのエンジン(wingopt.lp など)は NativeBackend として既定で登録される。
関連:_core.pyi(engine_ids・solve)、solve.py。
"""

from __future__ import annotations

import functools
import json
from collections.abc import Callable
from typing import Any, ClassVar, Protocol

from wingopt import _core
from wingopt.config import Config


class Backend(Protocol):
    """求解の実行役。結果は JSON を読み込んだ辞書(log.py の Log 変換が Log にする)で返す。"""

    @property
    def id(self) -> str:
        """バックエンドの ID。"""
        ...

    def validate(self, config: Config) -> None:
        """パラメータを検証する(誤りは ConfigError)。"""
        ...

    def solve(self, model: _core.IrModel, config: Config) -> dict[str, Any]:
        """モデルを解く。"""
        ...


class NativeBackend:
    """Rust のエンジンを使うバックエンド。"""

    def __init__(self, engine_id: str) -> None:
        self._id = engine_id

    @property
    def id(self) -> str:
        """エンジン ID。"""
        return self._id

    def validate(self, config: Config) -> None:
        """パラメータをエンジンのレジストリで検証する。"""
        _core.validate_params(self._id, dict(config.params))

    def solve(self, model: _core.IrModel, config: Config) -> dict[str, Any]:
        """ネイティブで解き、結果の JSON を辞書にして返す。"""
        text = _core.solve(
            model,
            self._id,
            threads=config.threads,
            time_limit=config.time_limit,
            seed=config.seed,
            params=dict(config.params),
            verify=config.verify,
        )
        result: dict[str, Any] = json.loads(text)
        return result


class BackendFactory:
    """ID → バックエンドの作り方、のレジストリ。

    >>> BackendFactory.create("wingopt.lp").id
    'wingopt.lp'
    """

    _makers: ClassVar[dict[str, Callable[[], Backend]]] = {}

    @classmethod
    def register(cls, backend_id: str, maker: Callable[[], Backend]) -> None:
        """バックエンドを登録する(同じ ID は上書き)。"""
        cls._makers[backend_id] = maker

    @classmethod
    def ids(cls) -> list[str]:
        """登録済みの ID。"""
        return sorted(cls._makers)

    @classmethod
    def create(cls, backend_id: str) -> Backend:
        """ID でバックエンドを作る。未登録なら ConfigError。"""
        maker = cls._makers.get(backend_id)
        if maker is None:
            raise _core.ConfigError(f"未知のバックエンド {backend_id}(登録済み: {cls.ids()})")
        return maker()


def _register_native() -> None:
    for engine_id in _core.engine_ids():
        BackendFactory.register(engine_id, functools.partial(NativeBackend, engine_id))


_register_native()
