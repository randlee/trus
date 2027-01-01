# trus Hexide context

Trus owns immutable type/version definitions. See the [PRD](../../docs/prds/trus-lock-on-interop-types.md)
and [boundary map](../../docs/plans/phase-a/layers.md).

The schema crate supplies domain types and a store port. The service owns application checks.
SQLite owns transactions and storage guards. The daemon is the composition root and owns web
authentication. CLI and browser use the daemon over HTTP. Consumers run model and suite checks.
One outside consumer proves drift detection before phase acceptance. Use fixed inputs and
controlled fixtures.

SQLite records activity in the same transaction as the contract change. Global History records
successful contract writes from the database upgrade onward. Each entry stores the exact pin of
every target and the actor when known. History links to a target when the recorded pin is current.
Submitted identities and signed-in actors stay distinct.
