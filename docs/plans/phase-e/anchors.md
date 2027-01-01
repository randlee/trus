# Phase E anchors

The owner locked the listed scope in the Phase E intake. The acceptance checks below describe observable behavior on synthetic inputs.

| Anchor | Scope | Closing check |
|---|---|---|
| ANC-018 | CLI reads reuse existing daemon catalogue and type endpoints. Show requires an exact version and surfaces recorded sign-offs. Add help describes first-review files and accepted outcomes. | Capture CLI GET method and query for exact version and list filter, inspect state, pin and reviewer output, verify a missing exact version returns the existing fault, and assert help names the inputs and outcomes. |
| ANC-019 | Guarded add permits a missing key or an unreviewed Draft matching the expected digest. Evaluate the guard in the write transaction before clearing anything. | Sequence add, read, first review, guarded add for each first-review outcome. Compare persisted state, pin, sign-offs and history before and after refusal. Verify the legacy unconditional route separately. |
| ANC-020 | Failed export or capture prerequisites leave previous verified outputs intact. Use sitr 0.6.5 built-ins where the existing fixture behavior matches. | Run Bash and zsh examples with sentinel outputs, a forced failure after setup and a success control. Check output bytes, the exact directory, old captures, and the applicable 0.6.5 fixture results. |
| ANC-021 | Approval and Evidence render the stored note with line breaks and wrapping on narrow screens. | Render a synthetic multiline note with a long token in both real views and check exact text, newline preservation and wrapping. |
