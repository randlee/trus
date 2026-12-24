"""Verify the checked-in array drafts using Pydantic and JSON Schema."""

import hashlib
import json
from pathlib import Path
import runpy

from jsonschema import Draft202012Validator
from pydantic import ValidationError

PAIRS = Path(__file__).resolve().parent / "pairs"


def verify(stem, name, kind):
    model_path = PAIRS / f"{stem}_model.py"
    draft = json.loads((PAIRS / f"{stem}.json").read_bytes())
    definition = draft["definition"]
    schema = definition["schema"].encode()
    source = model_path.read_bytes()
    assert draft["key"]["name"] == name
    assert definition["kind"] == kind
    assert definition["layout"] is None and definition["enum_text"] is None
    assert definition["model"].encode() == source
    assert definition["renderings"]["rust"].encode() == (PAIRS / f"{stem}.rs").read_bytes()
    assert schema == (PAIRS / f"{stem}.schema.json").read_bytes()
    assert draft["schema_match"]["model_hash"] == hashlib.sha256(source).hexdigest()
    assert draft["schema_match"]["schema_hash"] == hashlib.sha256(schema).hexdigest()

    model = runpy.run_path(str(model_path))[name]
    document = json.loads(schema)
    assert model.model_json_schema() == document
    Draft202012Validator.check_schema(document)
    validator = Draft202012Validator(document)
    for sample in definition["samples"]:
        value = json.loads(sample["input"])
        assert validator.is_valid(value) == sample["valid"], sample["id"]
        try:
            result = model.model_validate_json(sample["input"])
        except ValidationError:
            assert not sample["valid"], sample["id"]
        else:
            assert sample["valid"], sample["id"]
            assert result.model_dump(mode="json") == json.loads(sample["expected"])
    print(f"{name}: both validators checked {len(definition['samples'])} labelled samples")


if __name__ == "__main__":
    verify("byte_array", "ByteArray", "array")
    verify("histogram8", "Histogram8", "struct")
