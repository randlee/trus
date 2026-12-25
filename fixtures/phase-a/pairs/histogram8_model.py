"""A channel and exactly 256 byte bins."""

from typing import Annotated

from pydantic import BaseModel, ConfigDict, Field

Byte = Annotated[int, Field(strict=True, ge=0, le=255)]


class Histogram8(BaseModel):
    model_config = ConfigDict(extra="forbid")
    channel: Byte
    bins: Annotated[list[Byte], Field(min_length=256, max_length=256)]
