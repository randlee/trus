# Phase F findings audit

Auditor: trus-qa. Branch integrate/phase-f, head b48756868bc7c3b0095d493a1f62ae405a3b44d3.
Inventory: 27 review findings (label stage:finding) + 31 plan-hardening findings (label stage:plan-finding, in the phase bead tree) = 58.
Unresolved: none.

Correction: trs-phase-f.waves-wave_2.wave-fix_discussion and findings .10 .12 .13 .14 .15 .17 record b6e4e055f643f7e196062f4fc8961fd0cb921b9a, which is not a commit.
The real commit is b6e4e05aeaf2732fbad5fd308014890085c083c0 (on the head). I copied the wrong SHA into those six close reasons in wave 2; notes on the beads now say so.

Evidence for review findings: fix commit is an ancestor of the head, and the fix was read in the wave reviews and spot-searched at the head.
Since ac9bd0e, where all wave-3 gates passed, the only code change is one CLI test; on the head trus-cli tests, clippy and fmt pass.
.6 and the plan-hardening findings are plan-record fixes with no code commit each: evidence is the bead close reason, the plan export at 146f95b and the phase plan gate. I did not re-check each against code.

```
finding id | fix SHA | landed (or: rejected | reason)
trs-phase-f.6 | 146f95b (plan text) | yes
trs-phase-f.7 | dc94bb2fcbfe0aaac5a218cdf17e86159af7991e | yes
trs-phase-f.8 | 445b39ac1bfb30c232a714ea3a55aa232f6d7509 | yes
trs-phase-f.9 | rejected | decision: Type.vue:216 puts exact-pin discussion and rejection in History as required by ANC-022. Keep the approved page for Phase F and have Rand assess discoverability on real consumer data.
trs-phase-f.10 | b6e4e05aeaf2732fbad5fd308014890085c083c0 | yes
trs-phase-f.11 | 89a57dd | yes
trs-phase-f.12 | b6e4e05aeaf2732fbad5fd308014890085c083c0 | yes
trs-phase-f.13 | b6e4e05aeaf2732fbad5fd308014890085c083c0 | yes
trs-phase-f.14 | b6e4e05aeaf2732fbad5fd308014890085c083c0 | yes
trs-phase-f.15 | b6e4e05aeaf2732fbad5fd308014890085c083c0 | yes
trs-phase-f.16 | rejected | duplicate: Same vacuous browser check and disposition as trs-phase-f.8. Report tests-only deletion as zero production savings.
trs-phase-f.17 | b6e4e05aeaf2732fbad5fd308014890085c083c0 | yes
trs-phase-f.18 | dc94bb2fcbfe0aaac5a218cdf17e86159af7991e | yes
trs-phase-f.19 | dc94bb2fcbfe0aaac5a218cdf17e86159af7991e | yes
trs-phase-f.20 | dc94bb2fcbfe0aaac5a218cdf17e86159af7991e | yes
trs-phase-f.21 | 04a438ab92f06d9f3e21ce1270d2e39a3906de5c | yes
trs-phase-f.22 | rejected | declined: contract.rs:716 is a published Schema API. Review could not rule out external consumers, so retain the compatible wrapper.
trs-phase-f.23 | 04a438ab92f06d9f3e21ce1270d2e39a3906de5c | yes
trs-phase-f.24 | rejected | declined: contract.rs:1002 compares canonical definition bytes. Derived numeric equality can equate signed zero spellings, so the proposed typed comparison could hide a pinned definition change.
trs-phase-f.25 | rejected | duplicate: Same dropped global JSON flag and one shared local-command renderer as trs-phase-f.7.
trs-phase-f.26 | ac9bd0e18bb72395e0017366cb03015ad0f6e292 | yes
trs-phase-f.27 | rejected | duplicate: Same false-success notice as trs-phase-f.26 at App.vue:189.
trs-phase-f.28 | 75be6a1c582094dfd748d53591808e8d8d2213ef | yes
trs-phase-f.29 | ac9bd0e18bb72395e0017366cb03015ad0f6e292 | yes
trs-phase-f.30 | ac9bd0e18bb72395e0017366cb03015ad0f6e292 | yes
trs-phase-f.31 | b48756868bc7c3b0095d493a1f62ae405a3b44d3 | yes
trs-phase-f.32 | rejected | Duplicate of trs-phase-f.31; one test-only correction removes the fixture-specific deadline.
trs-phase-f-ph-f2-c1-1 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-10 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-11 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-12 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-2 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-3 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-4 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-5 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-6 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-7 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-8 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c1-9 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c2-1 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c2-2 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c2-3 | 146f95b (plan records) | yes
trs-phase-f-ph-f2-c2-4 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-1 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-10 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-2 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-3 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-4 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-5 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-6 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-7 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-8 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c1-9 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c2-1 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c2-2 | 146f95b (plan records) | yes
trs-phase-f-ph-f4-c2-3 | 146f95b (plan records) | yes
trs-phase-f-ph-f6-c1-1 | 146f95b (plan records) | yes
trs-phase-f-ph-f6-c1-2 | 146f95b (plan records) | yes
```

Addendum after the audit: trs-phase-f.34 was filed by the phase-end review. trs-phase-f.34 | d2a2ef7a679ddbab16e342dbd1e9f0a9451049af | yes (docs, PR 70). Inventory 59, unresolved none.
