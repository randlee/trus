# Capture type source for review with sitr

Use [sitr 0.6.4](https://github.com/randlee/sc-agent/releases/tag/v0.6.4)
in a clean checkout of the source you are reviewing. Set `commit` to the
approved full commit ID before running the recipe. This example assumes
`example.rs`, `example.py`, and `example.h` contain a synthetic `DemoPair`
declaration each. The C example uses `typedef struct PACKED DemoPair { … }
DemoPair;` and declares `void demo_pair_clear(DemoPair *pair);`.

Check the version and checkout before proceeding. Write captures outside
the checkout so you can keep the source tree clean.

```sh
test "$(sitr --version)" = 'sitr 0.6.4' &&
  test "$(git rev-parse HEAD)" = "$commit" &&
  test -z "$(git status --porcelain)" &&
  scratch=$(mktemp -d "${TMPDIR:-/tmp}/sitr-review.XXXXXX")
```

Filter each query by the exact `name` capture and require exactly one match.
An empty result or more than one match fails the extraction. In CI, treat
both as a failed check. C annotations and macros can hide declarations from
the parser even when the query exits successfully.

Mask only explicitly identified annotation macros on a temporary copy.
Replace each token with the same number of spaces and preserve line breaks.
Here the macro set consists of `PACKED` only. Inspect the source first so
you mask annotation tokens where appropriate and keep the original for
review. A same-width mask preserves coordinates. The synthetic C typedef
query matches the typedef itself once, including its body.

```sh
one_match() {
  jq -e --arg name "$1" '
    select(.ok) | [.value[] | select(any(.captures[];
      .name == "name" and .text == [$name]))]
    | select(length == 1) | .[0]
  '
}

sitr query structs --language rust example.rs | one_match DemoPair > "$scratch/rust.json"
sitr query --language python --query '(class_definition name: (identifier) @name) @item' \
  example.py | one_match DemoPair > "$scratch/python.json"
perl -pe 's/\bPACKED\b/" " x length($&)/ge' example.h > "$scratch/masked.h"
sitr query --language c --query '(type_definition declarator: (type_identifier) @name) @item' \
  "$scratch/masked.h" | one_match DemoPair > "$scratch/c-abi.json"
```

For C signatures, query declarations separately. With a macro-prefixed
pointer return, the reported text can begin after the prefix. Read the
reported lines from the original file. If there are several declarations
on one line, resolve the declaration boundaries before accepting that line
as a capture.

```sh
sitr query --language c --query '
  ((comment)* @item . (declaration declarator: [
    (function_declarator declarator: (identifier) @name)
    (pointer_declarator declarator: (function_declarator declarator: (identifier) @name))
    (pointer_declarator declarator: (pointer_declarator declarator: (function_declarator declarator: (identifier) @name)))
  ]) @item)
' "$scratch/masked.h" | one_match demo_pair_clear > "$scratch/c-signature.json"
```

Use the inclusive, one-based line range to read exact bytes from each original
file. The Python capture is the class body and header. Include any supporting
imports or definitions separately when reviewers need them. Keep source commit,
file, line range and query privately for reproducibility, and review the
captures before submitting. Use the `rust`, `python`, and `c-abi` keys under
`definition.renderings`. The stored rendering strings contribute to the
definition digest, including their whitespace.

```sh
python3 - "$scratch" <<'PYCODE'
import json
import sys
from pathlib import Path

scratch = Path(sys.argv[1])
source_files = {
    "rust": "example.rs",
    "python": "example.py",
    "c-abi": "example.h",
    "c-signature": "example.h",
}
for capture, filename in source_files.items():
    item = json.loads((scratch / f"{capture}.json").read_bytes())
    start, end = item["lines"]
    lines = Path(filename).read_bytes().splitlines(keepends=True)
    if not 1 <= start <= end <= len(lines):
        raise SystemExit(f"invalid line range: {capture}")
    (scratch / f"{capture}.txt").write_bytes(b"".join(lines[start - 1 : end]))
PYCODE
jq -n --rawfile rust "$scratch/rust.txt" --rawfile python "$scratch/python.txt" \
  --rawfile c "$scratch/c-abi.txt" --rawfile signature "$scratch/c-signature.txt" \
  '{rust:$rust, python:$python, "c-abi":($c + $signature)}' > "$scratch/renderings.json"
```

## Draft interop-1 form

This **draft** is an example of shared layout data for `definition.layout`.
Trus treats it as uninterpreted JSON and stores it as part of the canonical
definition, with object keys sorted recursively and array order preserved.
Consumers must agree on its meaning and check it in their tests. Use symbolic shared types and function IDs here. Record the
actual symbols, native libraries, and Python module or class mappings in each
consumer's evidence alongside the tested commit and checks.

```json
{
  "format": "interop-1",
  "type": "DemoPair",
  "size": 4,
  "alignment": 2,
  "members": [
    {"member": "left", "json": "left", "offset": 0, "type": "u16", "unset": 65535},
    {"member": "right", "json": "right", "offset": 2, "type": "u16", "unset": 65535}
  ],
  "enums": {"DemoStatus": {"unset": 0, "ready": 1}},
  "signatures": [
    {"id": "clear_pair", "calling_convention": "C", "parameters": ["mut_ptr<DemoPair>"], "returns": "void"}
  ]
}
```

On every target you claim to support, have the native consumer check
`sizeof`, alignment, and member offsets against the form, and verify native
member types, enum discriminants, and the unset convention. Bind each
shared signature to the actual symbol and compile a call with the declared
signature. Have the Python consumer check its native layout when it binds
the C type, test aliases on input and canonical member names on output, and
check how unset is represented. Compare what both consumers observe against
the same exported pin, then report the tested target, mappings, commands and
outcomes. Keep private paths and source out of evidence sent to a shared
instance.
