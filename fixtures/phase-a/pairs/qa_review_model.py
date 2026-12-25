"""Model for submitted QA of the reports bound to a lock."""

from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, StringConstraints


class QaReview(BaseModel):
    model_config = ConfigDict(extra="forbid")
    reviewer: Annotated[str, StringConstraints(pattern=r"^[A-Za-z0-9._-]{1,64}@[A-Za-z0-9._-]{1,64}$")]
    evidence_digest: Annotated[str, StringConstraints(pattern=r"^[0-9a-f]{64}$")]
    outcome: Literal["pass", "fail", "skip"]
    notes: str
