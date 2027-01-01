# Phase F design and closing checks

The owner approved planning for export, offline checking, rejection, dialogue and deferred issues in the Phase F brief. This document records the implementation choices for that scope.

## ANC-022 and ANC-023 · Decisions and discussion

Use the existing Type page and SQLite boundary. Add an ordered, append-only discussion table keyed by exact type name/version, storing the referenced definition digest with each entry. Store human rejection reasons in the same table. Keep the existing release-state enum and released evidence records. The additive migration must open a synthetic database built with the 0.1.2 schema and preserve its existing pins, state, reports and history. Comments and rejection history survive a corrected add. A Drop keeps the separate discussion records and cannot clear a previously rejected pin; if a key is added again, its prior records are visible.

A signed-in approver submits the exact Proposed pin, its review token and a nonblank reason. In one transaction, check the pin, token and state, append the rejection, clear first sign-offs and return the type to Draft. The latest rejection of the current Draft pin appears on its catalogue row. Refuse re-promotion of the rejected digest even after a same-bytes re-add or a new pass. A new digest can proceed through the existing first review flow. Reject unauthenticated, stale, Draft, Locked and Released cases before modifying anything.

A comment targets the current exact pin of one type/version. Later revisions keep previous-pin comments visibly marked as earlier. Allow commentary on a released pin without mutating its definition, sign-offs, evidence or state. Human authorship comes from the existing same-origin session. Agent authorship is a submitted identity displayed as agent@team with an attribution label; it carries no approval authority. Session failures cannot fall back to agent mode. Treat user text as plain text and bound it to 4,000 UTF-8 bytes. Use the existing trusted clock and sequence entries in the Store transaction. No thread nesting, approval via comment, new login, or batch rejection.

Wire draft: extend StoredType with defaulted discussion and TypeSummary with an optional current rejection. Add one comment POST and one authenticated reject POST; reuse existing type and catalogue reads. A browser comment uses the session; an explicit agent comment uses the existing ATM identity convention. Confirm unchanged persisted state for refusals and session expiry; demonstrate that old comments survive a new digest and that agent submission cannot reject.

## ANC-024 · Export and offline verification

Keep exact export as-is. Add `trus export --all --state locked|released --out DIR`. Reuse the catalogue and exact export routes, using the selected exact pins. Export a versioned `index.json` with ordered pin and relative definition-file entries, plus exact canonical definition bytes. Use generated flat member names for the files. Reserve a new destination without overwriting an existing path; publish the index last as the completion marker. If a listed pin disappears, changes, or can no longer be exported before its exact export, fail and leave no completed index. The index describes the selected catalogue read; it is not a server-wide transaction.

`trus verify DIR` and `trus verify DIR/index.json` check the entire bundle offline. `trus verify FILE` accepts a listed definition in its bundle, or a standalone legacy definition with an adjacent `pin.json`. Reuse the existing exact-key and digest checks and canonical byte framing. Reject invalid index versions, duplicate members, missing data, unsafe relative paths and symlinked member files. Report failures with a nonzero exit and identify the failing member; do not connect to the daemon. Check a good folder and single definition, same bytes under a wrong key, changed bytes, a missing member, a corrupt index and a pre-existing output directory.

## ANC-025 and ANC-026 · Existing UI and test obligations

Add a sample comparison to the existing confirmation panel and show old versus current samples by ID, including validity, input and expected output. Show a sample-only change even when field projections match. Keep approval controls unchanged. Test the real browser/session boundary with deterministic readiness and a negative control for rejection or sample-only rendering. Preserve the fixed clock and existing assertions. Reuse one pin projection for Store reads and reverse references without changing results.

Phase F delivers exact-pin comments and human rejection history from trs-1uj. A human may record a decision to accept a limitation as a comment and then use the existing lock flow. Structured concern states, archived pre-existing first sign-offs and an additional lock gate remain follow-up work. The current first-review and required evidence rules still govern approval. A comment on a dropped key is refused; past entries reappear if that key is re-added.

Verify checks local consistency against the supplied pin or index. A replaced index does not authenticate itself.
