# Phase A findings audit

Pinned integration head: `7b802812c4680002374b3cb65ae85608a8470dd7` (integrate/phase-a). Quality-mgr trus-qa.

Total: 289 findings (229 stage:finding, 60 stage:plan-finding). Fixed and landed: 215. Rejected with a reason: 73. Unresolved: 1.

Unresolved: trs-phase-a.158, now tracked as trs-phase-a.265 (open, minor, not blocking).

Method: commit ancestry checked by script for every SHA; current source checked by five delegated agents, flagged items rechecked by quality-mgr. Source was read; per-finding tests were not rerun (the full suite passed at this head in the phase review). Where a plan-stage bead records no SHA, the commit is attributed from the review round. Report-only IDs not in the inventory are line-budget decision beads.

```
trs-phase-a.19 | c69cf34 | yes
trs-phase-a.20 | c69cf34 | yes
trs-phase-a.21 | c69cf34 | yes
trs-phase-a.22 | c69cf34 | yes | design replaced by exact references (decision .43)
trs-phase-a.23 | c69cf34 | yes
trs-phase-a.24 | c69cf34 | yes
trs-phase-a.25 | c69cf34 | yes
trs-phase-a.26 | c69cf34 | yes
trs-phase-a.27 | c69cf34 | yes
trs-phase-a.28 | c69cf34 | yes
trs-phase-a.29 | c69cf34 | yes
trs-phase-a.30 | c69cf34 | yes
trs-phase-a.31 | c69cf34 | yes
trs-phase-a.32 | c69cf34 | yes
trs-phase-a.33 | c69cf34 | yes
trs-phase-a.34 | c69cf34 | yes
trs-phase-a.35 | rejected | Declined: the production line-budget guideline is Proposed; keep planning estimates and add no lint budgets (c69cf34). | decline reason is out of date: budgets were added later (dad603b)
trs-phase-a.36 | c69cf34 | yes
trs-phase-a.37 | c69cf34 | yes
trs-phase-a.38 | c69cf34 | yes
trs-phase-a.39 | c69cf34 | yes
trs-phase-a.40 | c69cf34 | yes
trs-phase-a.41 | rejected | Batch decision .18 now blocks the model and service as well as the CLI (c69cf34).
trs-phase-a.50 | 30895df | yes
trs-phase-a.51 | 30895df | yes
trs-phase-a.52 | 30895df | yes
trs-phase-a.53 | 30895df | yes
trs-phase-a.54 | 30895df | yes
trs-phase-a.55 | 2e433d8 | yes | commit attributed, not recorded on the bead
trs-phase-a.56 | 2e433d8 | yes | commit attributed, not recorded on the bead
trs-phase-a.57 | a364cf3b09c3d32c4ecdc8dcda604e5d57e91873 | yes
trs-phase-a.58 | 0a2bfad | yes
trs-phase-a.59 | fbf60eb | yes
trs-phase-a.60 | 4249a14 | yes
trs-phase-a.61 | rejected | decision: The HTTP-only dependency check can be enforced without moving StoreError across crates. Separate the legacy sc-storage error adapter in later boundary work.
trs-phase-a.62 | da33efe | yes
trs-phase-a.63 | rejected | duplicate: Covered by .88: the same unconditional 401 override drops the typed fault and confuses sign-in/session state.
trs-phase-a.64 | 0a2bfad | yes
trs-phase-a.65 | rejected | declined: The Stores adapter is an explicit Phase A boundary decision (layers.md, Store row). Relocating it is architecture churn and leaves the release behavior unchanged.
trs-phase-a.66 | b5b4c0b | yes
trs-phase-a.67 | b5b4c0b | yes
trs-phase-a.68 | b5b4c0b | yes
trs-phase-a.69 | 4ab5da0 | yes
trs-phase-a.70 | 4249a14 | yes
trs-phase-a.71 | 3f53f59 | yes
trs-phase-a.72 | 1c81d91 | yes
trs-phase-a.73 | rejected | declined: The endpoint literals are static utoipa route declarations and existing client paths are covered by integration. A new constants catalogue or macro layer would add indirection to fix no reported mismatch.
trs-phase-a.74 | ee3ab02 | yes | remaining two-place rule agrees; covered by deferred .236
trs-phase-a.75 | b5b4c0b | yes
trs-phase-a.76 | dda8f74 | yes
trs-phase-a.77 | dda8f74 | yes
trs-phase-a.78 | ee3ab02 | yes
trs-phase-a.79 | rejected | duplicate: .82 includes refreshing the detail and evidence views after a transition.
trs-phase-a.80 | rejected | duplicate: .85 covers exact-byte hashing and the same fix includes the Rust-side pin recomputation requested here.
trs-phase-a.81 | rejected | duplicate: Same immutable Ops registration failure as .75.
trs-phase-a.82 | dda8f74 | yes
trs-phase-a.83 | rejected | duplicate: Same premature confirmation and failed detail load as .77.
trs-phase-a.84 | 4249a14 | yes
trs-phase-a.85 | c78f5ef | yes
trs-phase-a.86 | 4ab5da0 | yes
trs-phase-a.87 | rejected | duplicate: Filtered Released calculation is included in the wider baseline fix .78.
trs-phase-a.88 | da33efe | yes
trs-phase-a.89 | f86a6bd | yes
trs-phase-a.90 | c78f5ef | yes | CLI request bound is 30s, below the 120s hang guard
trs-phase-a.91 | 480de8d | yes
trs-phase-a.92 | rejected | duplicate: Same redundant successful-list envelope as .72.
trs-phase-a.93 | rejected | duplicate: .69 includes both existing digest/hash checks and preserves the documented early CLI refusal.
trs-phase-a.94 | rejected | duplicate: Same unused Stores registration input as .68.
trs-phase-a.95 | rejected | duplicate: Same duplicate TypeState spelling table as .70.
trs-phase-a.96 | da33efe | yes
trs-phase-a.97 | da33efe | yes
trs-phase-a.98 | 0a2bfad | yes
trs-phase-a.99 | fbf60eb | yes
trs-phase-a.100 | fbf60eb | yes
trs-phase-a.101 | 47f5e6a | yes | the four sign-off inputs have no optional fields; OpenAPI residual deferred as .170
trs-phase-a.102 | rejected | decision: schema/contract.rs:546 follows the approved token preimage. decision-first-signoff-token keeps it in Phase A and requires a complete matching browser snapshot. Binding first sign-offs and schema-match requires [audit note ends here]
trs-phase-a.103 | 4249a14 | yes
trs-phase-a.104 | 4249a14 | yes
trs-phase-a.105 | rejected | decision: store-sqlite/contract.rs:451-493 takes repeated reads under the writer. A cross-read preload changes the transaction and reference read model, so defer until a measured workload makes the needed scope clear.
trs-phase-a.106 | 4249a14 | yes
trs-phase-a.107 | rejected | decision: store-sqlite/contract.rs:245 uses the approved SharedDb transaction boundary. Changing read isolation and the adapter path needs separate review and measured contention.
trs-phase-a.108 | fbf60eb | yes
trs-phase-a.109 | rejected | decision: schema/membership.rs:83 is explicitly preserved in Wave 1's Store ownership, schema membership and Proof gates. Deleting the module and check needs a later plan decision despite the single runtime engine.
trs-phase-a.110 | rejected | declined: schema/lib.rs:227 has deliberate diagnostic credential-redaction coverage. Removing the redaction utility and tests is wider than deleting obsolete engine variants and the unused service re-export.
trs-phase-a.111 | rejected | decision: api-types/cron.rs:13 is covered by the approved preserved cron contract. Repair and test the feature now via .75. Removing the feature or changing public feature shape requires a later owner decision.
trs-phase-a.112 | 4249a14 | yes
trs-phase-a.113 | fbf60eb | yes
trs-phase-a.114 | 3f53f59 | yes
trs-phase-a.115 | 3f53f59 | yes
trs-phase-a.116 | c78f5ef | yes
trs-phase-a.117 | 7ecbf20 | yes
trs-phase-a.118 | c78f5ef | yes
trs-phase-a.119 | c78f5ef | yes
trs-phase-a.120 | 4ab5da0 | yes
trs-phase-a.121 | 4ab5da0 | yes
trs-phase-a.122 | 9f2f28c | yes
trs-phase-a.123 | 1c81d91 | yes
trs-phase-a.124 | rejected | declined: daemon/composition.rs:298 accepts literal credential strings. EnvSource aliases also parse JSON scalars and could change a valid numeric signer name, so the proposed substitution changes supported configuration
trs-phase-a.125 | 1c81d91 | yes
trs-phase-a.126 | 1c81d91 | yes
trs-phase-a.127 | 480de8d | yes
trs-phase-a.128 | rejected | declined: daemon/auth.rs:95 protects existing live sessions from accidental token replacement. The guard is a defensive invariant and the proposed overwrite removes it.
trs-phase-a.129 | 480de8d | yes
trs-phase-a.130 | 9f2f28c | yes
trs-phase-a.131 | rejected | decision: daemon/observability_adapter_tests.rs:303 exercises process cleanup used by the existing adapter test. Defer deletion until deterministically equivalent panic and child-cleanup coverage is shown.
trs-phase-a.132 | 1c81d91 | yes
trs-phase-a.133 | rejected | duplicate: daemon/lib.rs:23 raises the same cron-scope decision as AC-F13. The declared feature still needs the existing .75 implementation fix.
trs-phase-a.134 | rejected | decision: daemon/routes.rs:279 derives scheme from trusted request data and the approved phase defaults to loopback HTTP. A TLS-proxy deployment contract or trusted public-origin setting needs an owner decision and no fo
trs-phase-a.135 | dda8f74 | yes
trs-phase-a.136 | dda8f74 | yes
trs-phase-a.137 | dda8f74 | yes
trs-phase-a.138 | ee3ab02 | yes
trs-phase-a.139 | ee3ab02 | yes
trs-phase-a.140 | dda8f74 | yes
trs-phase-a.141 | dda8f74 | yes
trs-phase-a.142 | dda8f74 | yes
trs-phase-a.143 | ee3ab02 | yes
trs-phase-a.144 | ee3ab02 | yes
trs-phase-a.145 | f86a6bd | yes
trs-phase-a.146 | f86a6bd | yes
trs-phase-a.147 | f86a6bd | yes
trs-phase-a.148 | f86a6bd | yes
trs-phase-a.149 | f86a6bd | yes
trs-phase-a.150 | rejected | decision: ui/App.vue:16 does not implement a URL and browser-history contract. This wave restores navigation to the required views and correct scroll target. Persisting filters and introducing deep-link routing needs sep
trs-phase-a.151 | dda8f74 | yes
trs-phase-a.152 | da33efe | yes
trs-phase-a.153 | da33efe | yes
trs-phase-a.154 | 0c7370f | yes
trs-phase-a.155 | 0c7370f | yes
trs-phase-a.156 | b3e746d | yes
trs-phase-a.157 | b3e746d | yes
trs-phase-a.158 | b3e746d | no | fix removed by 2d7da18; tracked as trs-phase-a.265
trs-phase-a.159 | b3e746d | yes
trs-phase-a.160 | 0a2bfad | yes
trs-phase-a.162 | 29d7c03 | yes
trs-phase-a.163 | 29d7c03 | yes
trs-phase-a.164 | 29d7c03 | yes
trs-phase-a.165 | 60c7efb | yes
trs-phase-a.166 | 64f2dff | yes
trs-phase-a.167 | 8ceb144 | yes
trs-phase-a.168 | rejected | decision: cli/lib.rs:370-376 branches on the diagnostic of the shared validator, but the currently tested digest outcomes are correct. Plan a compatible shared digest-diagnostic API with Service in Phase B; no current re
trs-phase-a.169 | 64f2dff | yes
trs-phase-a.170 | rejected | decision: schema/contract.rs:129-140 publishes nested request objects more permissively than author ingress. The daemon rejects extra content before write. Defer request-specific OpenAPI closure to Phase B to preserve to
trs-phase-a.171 | 3ecf2de | yes
trs-phase-a.172 | 64f2dff | yes
trs-phase-a.173 | 29d7c03 | yes
trs-phase-a.174 | 29d7c03 | yes
trs-phase-a.175 | rejected | decision: daemon/routes.rs:85-92 retains a separate generic OpenAPI list type after removing duplicate dispatch. Its JSON shape and checked snapshots are equivalent. Defer the generated-schema refactor without changing t
trs-phase-a.176 | c35821d5e7515fd34e0377e2c6892633ad0d65d2 | yes
trs-phase-a.177 | c35821d5e7515fd34e0377e2c6892633ad0d65d2 | yes
trs-phase-a.178 | 75cc86be558a4abffb64211cd1d5d8f96cfb93db | yes
trs-phase-a.179 | 75cc86be558a4abffb64211cd1d5d8f96cfb93db | yes
trs-phase-a.180 | 4e145286544d56bce94c276f3a2dcef6e7a917dc | yes
trs-phase-a.181 | rejected | duplicate: Type.vue:45-48 hides the same middle replacement with unchanged head/tail rows already reproduced in trs-phase-a.176.
trs-phase-a.182 | rejected | duplicate: App.vue:245 suppresses the same refused transition and current-session rejection on navigation as trs-phase-a.178.
trs-phase-a.183 | rejected | duplicate: Type.vue:25-31 overlaps the same head/tail portions in the large-input fallback demonstrated in trs-phase-a.177.
trs-phase-a.184 | c35821d5e7515fd34e0377e2c6892633ad0d65d2 | yes
trs-phase-a.185 | 75cc86be558a4abffb64211cd1d5d8f96cfb93db | yes
trs-phase-a.186 | 75cc86be558a4abffb64211cd1d5d8f96cfb93db | yes
trs-phase-a.187 | 75cc86be558a4abffb64211cd1d5d8f96cfb93db | yes
trs-phase-a.188 | 75cc86be558a4abffb64211cd1d5d8f96cfb93db | yes
trs-phase-a.189 | 920a201338954221421874b5b4157e44b022a656,3309b38 | yes
trs-phase-a.190 | 920a201338954221421874b5b4157e44b022a656,3309b38 | yes
trs-phase-a.191 | 2a38836c7b5a117b4429b6791c0c1117eef3f18a,3309b38 | yes
trs-phase-a.192 | 2a38836c7b5a117b4429b6791c0c1117eef3f18a,3309b38 | yes
trs-phase-a.193 | 2a38836c7b5a117b4429b6791c0c1117eef3f18a,3309b38 | yes
trs-phase-a.194 | 9319c75cc398774e7f1c4b68d9731a853848e559 | yes
trs-phase-a.195 | 920a201338954221421874b5b4157e44b022a656 | yes
trs-phase-a.196 | 2a38836c7b5a117b4429b6791c0c1117eef3f18a | yes
trs-phase-a.197 | 2a38836c7b5a117b4429b6791c0c1117eef3f18a | yes
trs-phase-a.198 | 8b5e91bc71de0e68a5e65bc21e9b245f51aad1a3 | yes
trs-phase-a.199 | 112658222ab464d2482533f0da004483576dbd9a | yes
trs-phase-a.200 | 36d04a844ead29b62a362b9b6c49f0270029a362 | yes
trs-phase-a.201 | 36d04a844ead29b62a362b9b6c49f0270029a362 | yes
trs-phase-a.202 | 36d04a844ead29b62a362b9b6c49f0270029a362 | yes
trs-phase-a.203 | 36d04a844ead29b62a362b9b6c49f0270029a362 | yes
trs-phase-a.204 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.205 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.206 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.207 | 28e512078f6b98e517600ffd6e3f617f42877de7 | yes
trs-phase-a.208 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.209 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.210 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.211 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.212 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.213 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.214 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.215 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.216 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.217 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.218 | 4965fcd445a38023c49ea187be13efe6fe25dc26 | yes | recovery is by catalogue navigation, as the fix bead allowed
trs-phase-a.219 | 4965fcd445a38023c49ea187be13efe6fe25dc26 | yes
trs-phase-a.220 | bddae105e23b4cdd47d7b17fccfd4dc113396a22 | yes
trs-phase-a.221 | 4965fcd445a38023c49ea187be13efe6fe25dc26 | yes
trs-phase-a.222 | bddae105e23b4cdd47d7b17fccfd4dc113396a22 | yes
trs-phase-a.223 | d6c21169bf2947b1f99cc30eb81143e413479d2e | yes
trs-phase-a.224 | d6c21169bf2947b1f99cc30eb81143e413479d2e | yes
trs-phase-a.225 | 4965fcd445a38023c49ea187be13efe6fe25dc26 | yes
trs-phase-a.226 | 4965fcd445a38023c49ea187be13efe6fe25dc26 | yes
trs-phase-a.227 | 4965fcd445a38023c49ea187be13efe6fe25dc26 | yes
trs-phase-a.228 | d6c21169bf2947b1f99cc30eb81143e413479d2e | yes
trs-phase-a.229 | d6c21169bf2947b1f99cc30eb81143e413479d2e | yes
trs-phase-a.230 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.231 | d6c21169bf2947b1f99cc30eb81143e413479d2e | yes | case count fixed; label/fact duplication deferred as .236
trs-phase-a.232 | rejected | Wave 5 architect triage retained or deferred this code. See the finding-specific triage_reason and removal disposition.
trs-phase-a.233 | 26d5efeb61e98fadb083ed7d3bed5ad1f2780a9f | yes
trs-phase-a.234 | 26d5efeb61e98fadb083ed7d3bed5ad1f2780a9f | yes
trs-phase-a.235 | 44c8cedba4c8000d1e4213db70efd77a092cee7c | yes
trs-phase-a.236 | rejected | deferred: Type.vue:44 and Catalogue.vue:23 use different state presentation. Both retain the actual state and the typed blocker; align wording in future UI work.
trs-phase-a.237 | 26d5efeb61e98fadb083ed7d3bed5ad1f2780a9f | yes
trs-phase-a.238 | 44c8cedba4c8000d1e4213db70efd77a092cee7c | yes
trs-phase-a.239 | rejected | deferred: App.vue:348-353 shows the readable load-failure alert and effective Retry outside the centered page column. Alignment is presentation polish.
trs-phase-a.240 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.241 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.242 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.243 | 9b7b2778b0b5d2826afa803636425d07317c5a51 | yes
trs-phase-a.244 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.245 | 9b7b2778b0b5d2826afa803636425d07317c5a51 | yes
trs-phase-a.246 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.247 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.248 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.249 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.250 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.251 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.252 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.253 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.254 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.255 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.256 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.257 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.258 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.259 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.260 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.261 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.262 | rejected | Simplify triage retained this code or carried it forward. See triage_reason for the specific coverage, compatibility or sequencing rationale.
trs-phase-a.263 | rejected | deferred: App.vue:69 and :77 clear the same route error twice. Both produce the same settled route and the duplicate has no observed behavior defect. Carry one-line cleanup.
trs-phase-a.264 | rejected | deferred: Approval.vue:22-36 omits kind, samples, references and required_cases from the outside-field comparison. The displayed claim is scoped to projected fields. The Type page exposes the stored metadata, Approval ex
trs-phase-a-ph-s2-c1-plan-scope-001 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-002 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-003 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-004 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-005 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-006 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-007 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-008 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-009 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-010 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-011 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-012 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-m1 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c1-plan-scope-m2 | a45ac55 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-013 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-014 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-015 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-016 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-017 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-018 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-019 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-020 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-m1 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s2-c2-plan-scope-m2 | 737fdb5 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-001 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-002 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-003 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-004 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-005 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-006 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-007 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-008 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-009 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-010 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-011 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-012 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-013 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-014 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-015 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c1-plan-crit-016 | 63a23fa | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c2-plan-crit-017 | 3bd6106 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c2-plan-crit-018 | 3bd6106 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c2-plan-crit-019 | 3bd6106 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c2-plan-crit-020 | 3bd6106 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s4-c2-plan-crit-021 | 3bd6106 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s6-c1-cqa-f001 | 0543cf0 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s6-c1-cqa-f002 | 0543cf0 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s6-c1-cqa-f003 | 0543cf0 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s6-c1-cqa-f004 | 0543cf0 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s6-c1-cqa-f005 | 0543cf0 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s6-c1-cqa-f006 | 0543cf0 | yes | commit attributed, not recorded on the bead
trs-phase-a-ph-s6-c1-cqa-f007 | 0543cf0 | yes | commit attributed, not recorded on the bead
```
