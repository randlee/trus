# trus Hexide context

Trus owns immutable type/version definitions. See the [PRD](../../docs/prds/trus-lock-on-interop-types.md)
and [boundary map](../../docs/plans/phase-a/layers.md).

The schema crate supplies domain types and a store port. The service owns application checks.
SQLite owns transactions and storage guards. The daemon is the composition root and owns web
authentication. CLI and browser use the daemon over HTTP. Consumers run model and suite checks.
One outside consumer proves drift detection before phase acceptance. Use fixed inputs and
controlled fixtures.

SQLite records activity in the same transaction as the contract change. Global History records
successful writes from the database upgrade onward, with the recorded actor and exact pin where
available. Submitted identities and trusted, signed-in approval actors stay distinct.
