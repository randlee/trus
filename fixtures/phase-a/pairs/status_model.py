"""Model for the wire status of a type version."""

from typing import Literal

from pydantic import RootModel


class TypeStatus(RootModel[Literal["draft", "proposed", "locked", "released"]]):
    pass
