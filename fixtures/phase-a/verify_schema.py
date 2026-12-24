"""Regenerate schemas from the checked-in model sources and verify draft inputs."""

import hashlib
import json
from pathlib import Path
import runpy

ROOT = Path(__file__).resolve().parent
CASES = (
    ("pin", "Pin", "pin.json"),
    ("status", "TypeStatus", "status.json"),
    ("case_report", "CaseReport", "report-40.json"),
    ("qa_review", "QaReview", "qa.json"),
)


def verify(stem, model, sample):
    source_path = ROOT / "pairs" / f"{stem}_model.py"
    source = source_path.read_bytes()
    submission = json.loads((ROOT / "pairs" / f"{stem}.json").read_bytes())
    definition = submission["definition"]
    match = submission["schema_match"]
    schema = definition["schema"].encode()
    for label, actual, expected in (
        ("model source", definition["model"].encode(), source),
        ("model digest", match["model_hash"], hashlib.sha256(source).hexdigest()),
        ("schema digest", match["schema_hash"], hashlib.sha256(schema).hexdigest()),
        ("outcome", match["outcome"], "pass"),
    ):
        if actual != expected:
            raise ValueError(f"{stem}: {label} mismatch")
    cls = runpy.run_path(str(source_path))[model]
    if cls.model_json_schema() != json.loads(schema):
        raise ValueError(f"{stem}: generated JSON Schema differs")
    cls.model_validate_json((ROOT / "evidence" / sample).read_bytes())
    print(f"{model}: source hashes, schema and sample verified")


if __name__ == "__main__":
    for case in CASES:
        verify(*case)
