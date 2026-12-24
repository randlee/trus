"""Model for a source-attributed consumer case report."""

from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, StringConstraints


class CaseKey(BaseModel):
    model_config = ConfigDict(extra="forbid")
    repo: str
    language: str
    suite: str
    case_id: str


class Artifact(BaseModel):
    model_config = ConfigDict(extra="forbid")
    path: str
    digest: Annotated[str, StringConstraints(pattern=r"^[0-9a-f]{64}$")]


class CaseReport(BaseModel):
    model_config = ConfigDict(extra="forbid")
    case: CaseKey
    outcome: Literal["pass", "fail", "skip"]
    repo_url: str
    commit: Annotated[str, StringConstraints(pattern=r"^([0-9a-f]{40}|[0-9a-f]{64})$")]
    command: str
    artifacts: list[Artifact]
