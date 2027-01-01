# Phase G intent

Base is `origin/develop` at `c955d2aa800005483248a253b651b5d87ac6d517`.
The work branch is `phase-g`. Sprint briefs live in Beads under `trs-phase-g`.

## Owner request

> 1. version # of trus is not available on web-ui  as far as I can tell.  Can we add it subtly?  either a tool-tip when I mouse-over 'trus' logo in upper right or as a 1/2 tone (grey) smaller font subscript after 'trus'?
> 2. comment and reject reason boxes are way too small.  they should span full width of ui and support at probably ~10 lines of text (possibly fewer if rendered on phone.  Is three a reason to have 2 edit controls?  couldn't we simply have two buttons for 'comment' and 'reject' w/ a single edit control?3. there should be a 'history' view which aggregates history of everything that has happened on the database, who made the change w/ links where appropriate to the type (if 100 types are added do not put 100 items w/ 100 links.  i.e. we should use strategic aggregation of information, or possibly nesting to keep clean/usable ux).

## Design decisions

- Show the release version as muted inline text next to the brand. Read it at build time from the shipped OpenAPI snapshot.
- Share a full-width editor across comment and rejection actions. Preserve current permissions, pin checks, and failure behavior.
- Provide database-wide type and contract write history. Start with an empty activity log on rollout and persist future changes alongside their mutations. Existing types appear when they are next changed. Mark missing actor information as unrecorded. Keep per-type history available.
- Show compact summaries by default. Open a group to browse its targets. The feed uses stored actor and exact type/version information where available.

- Highlight Type and Approval code blocks automatically using the stored rendering language and a bundled grammar library. Use plain text for unsupported languages.

## Proposed case reports

Owner decision relayed in ATM message `01MB9AKK0SYDD1HJRGD5NM0JKP`: accept reports for exact current Proposed pins so a human can see outcomes before deciding whether to lock. Keep reports through lock on the same pin. First sign-offs continue to attest the definition. Unlock clears reports and QA and keeps the first sign-offs. A draft reset through replacement or human rejection clears that proposal's reports. QA and release remain bound to the current lock and evidence.

Plan QA and finalization are pending. The lead owns start and dispatch.
