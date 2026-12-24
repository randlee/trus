"""A plain JSON sequence of byte integers."""

from typing import Annotated

from pydantic import Field, RootModel

Byte = Annotated[int, Field(strict=True, ge=0, le=255)]


class ByteArray(RootModel[list[Byte]]):
    pass
