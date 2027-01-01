# Phase F intent

Base commit `5ac4371ae64eb81e1cbe9c58cd80836625445710`.

| Anchor | Outcome | Source issues | Observable acceptance |
| --- | --- | --- | --- |
| ANC-022 | A signed-in approver rejects one exact proposed type with a reason. | trs-joqg | Rejection returns it to Draft, displays the reason in catalogue and history, and prevents promotion and lock of an actively rejected pin. Signed-in withdrawal restores eligibility for fresh review. Reject retains existing first reviews, and the token makes old approval screens stale after a decision. |
| ANC-023 | A person and a named agent can discuss a type version with messages tied to a pin. | trs-1uj | A human session produces an authenticated author. Agent comments display the submitted identity as agent@team. A correction keeps earlier messages visible under their old pin. |
| ANC-024 | Export all types in a selected eligible state to a portable folder and verify it offline. | trs-ked, offline part of trs-2z1 | The JSON index and exact definition bytes verify without a daemon. Missing or changed bytes and empty bundles return a failure exit status. |
| ANC-025 | See samples and sample-only changes during confirmation. | trs-x5y | The existing page shows validity, input and expected output and identifies a sample-only change. |
| ANC-026 | Complete the scoped deferred cleanup and preserve meaningful browser checks. | trs-phase-e.5, trs-phase-a.267, trs-i5do | Share one Store row-to-pin helper and run controlled browser/session checks that fail for the relevant regressions. |

The current approved design, lock authority and versioned model formats govern this work. Use synthetic fixtures and an existing-format database. Live comparison, workspace defaults, generated fixtures, certificate policy, proposed evidence reports, new approver roles and release publication remain outside Phase F. Phase E already delivered the guide safeguards in trs-phase-d.6 and trs-phase-d.7. The carried Vue dependency update (trs-ecv) remains open for a separate maintenance pass. Trus currently ships a client-rendered UI, and the Phase F acceptance checks do not depend on the upgrade.
