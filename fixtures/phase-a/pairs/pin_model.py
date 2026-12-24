"""Model for a pin exchanged by trus consumers."""

from typing import Annotated

from pydantic import BaseModel, ConfigDict, StringConstraints


KeyPart = Annotated[str, StringConstraints(pattern=r"^[A-Za-z0-9._:-]{1,64}$")]
Digest = Annotated[str, StringConstraints(pattern=r"^[0-9a-f]{64}$")]


class TypeKey(BaseModel):
    model_config = ConfigDict(extra="forbid")
    name: KeyPart
    version: KeyPart


class Pin(BaseModel):
    model_config = ConfigDict(extra="forbid")
    key: TypeKey
    digest: Digest
