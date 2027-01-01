# Phase G findings audit

Integration branch `phase-g`, head `2a274de281e4237cae815a3dc6e026dac3e392c6` (audited at `f85417a19cedc70ab3da6c1a8d2865cac705487d`; trs-phase-g.36 added when the head moved, which changed only plans/phase-g/phase-g.jsonl and phase-g-dag.html). Inventory: 35 findings. Unresolved: none.

```
trs-phase-g.1 | 1e7c7d0e1c897bcfe3d2dc2933d35f5d75691faa | landed yes
trs-phase-g.2 | 1e7c7d0e1c897bcfe3d2dc2933d35f5d75691faa | landed yes
trs-phase-g.3 | 1e7c7d0e1c897bcfe3d2dc2933d35f5d75691faa | landed yes
trs-phase-g.4 | 1e7c7d0e1c897bcfe3d2dc2933d35f5d75691faa | landed yes
trs-phase-g.6 | de669e3d91d11c7e85ed8afcfc37a8536d5b8b39 | landed yes
trs-phase-g.7 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.8 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.9 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.10 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.11 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.12 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.13 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.14 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.15 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.16 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.17 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.18 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.19 | 252234907ba17fe8ba1364a75709a2c3251f9670 | landed yes
trs-phase-g.20 | 2ac3349aab245c4fd863e6e3ed63925f046461dd | landed yes
trs-phase-g.21 | rejected | declined: Pre-existing PageHeader.vue:10 unused slot and related selectors are outside the changed History layout; removing shared public rendering affordances adds unrelated churn.
trs-phase-g.22 | 0efafcc3adfd4ef8e023c6ba200cad9d9cfe1c96 | landed yes
trs-phase-g.23 | rejected | declined: Pre-existing exported redact_url_credentials in schema/src/lib.rs:178 has no audited external consumer inventory; deleting a published credential-redaction API adds compatibility and diagnostic risk unrelated to Phase G.
trs-phase-g.24 | 462e0fdfcbbebea5b68d6317eb19ce162ab24763 | landed yes
trs-phase-g.25 | 0efafcc3adfd4ef8e023c6ba200cad9d9cfe1c96 | landed yes
trs-phase-g.26 | 0efafcc3adfd4ef8e023c6ba200cad9d9cfe1c96 | landed yes
trs-phase-g.27 | 462e0fdfcbbebea5b68d6317eb19ce162ab24763 | landed yes
trs-phase-g.28 | 462e0fdfcbbebea5b68d6317eb19ce162ab24763 | landed yes
trs-phase-g.29 | 0efafcc3adfd4ef8e023c6ba200cad9d9cfe1c96 | landed yes
trs-phase-g.30 | e8740426affedf8b2a24b47e7a509fc00edcfe54 | landed yes
trs-phase-g.31 | e8740426affedf8b2a24b47e7a509fc00edcfe54 | landed yes
trs-phase-g.32 | rejected | duplicate: Same unpopulated 390px measurement as trs-phase-g.31; one locator-driven test repair covers both.
trs-phase-g.33 | rejected | duplicate: Same missing current exact-pin navigation as trs-phase-g.30; same browser proof covers both.
trs-phase-g.34 | rejected | decision: The current alias map is safe and preserves all expected names. Moving the one-line cleanup to trs-1ytj preserves the frozen production bundle.
trs-phase-g.35 | rejected | Ceremony: corrected record to +8 nonblank test lines, 0 production. Pure whitespace follow-up is not a landing requirement.
trs-phase-g.36 | 2a274de281e4237cae815a3dc6e026dac3e392c6 | landed yes
```

29 fixed and landed, 6 rejected, deferred or duplicate.
- trs-phase-g.32 and .33 are duplicates of .31 and .30, whose fix landed.
- trs-phase-g.34 was decided as a deferral to trs-1ytj (open).
- Source: wave/phase-g-2 f1669e7 has the same tree as the pinned head. Source checks made at f861d8a carry: only ui/test/history.spec.ts differs.
