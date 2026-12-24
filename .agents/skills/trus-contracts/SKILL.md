---
name: trus-contracts
description: Submit and verify pinned trus model/schema contracts, reproduce consumer evidence, and submit independent QA sign-offs.
---

# Trus contract workflow

1. Read [the consumer guide](../../../docs/user/type-release.md) and
   [fixture format](../../../fixtures/phase-a/FORMAT.md). Run the Rust and
   Python fixture tests and the Pydantic verifier before submitting a new
   type or a new version of a format type.
2. Prepare one Draft submission with the exact source, JSON Schema,
   references, required cases and hash-bound schema comparison. Use synthetic
   samples and remove private values and source details that cannot be shared.
3. Submit and capture the exact pin. Submit the first review using a file
   with `pin`, `outcome` and `notes`. Set `ATM_IDENTITY` and `ATM_TEAM` to
   valid values. CI can supply both. The CLI attaches the submitted reviewer
   identity. The signed-in approver is the actor for group transitions.
4. After lock, fetch the pin from the configured daemon. In
   `trus --endpoint tcp:127.0.0.1:4177 export <type> --version <version> --digest <digest>`,
   substitute the actual daemon authority and port. Validate the digest from
   the returned bytes and run the consumer case for that exact version.
5. Record the credential-free Git remote URL, exact 40- or 64-character
   lowercase hexadecimal commit, reproduction command and artifact digests.
   Convert `git@github.com:org/repo.git` to
   `https://github.com/org/repo.git` for submission.
6. Independently reproduce the evidence before QA. Submit a QA manifest for
   the exact pin and lock with `evidence.kind` set to `qa` and
   `evidence.data` containing the current `evidence_digest`, `outcome` and
   `notes`. Use the QA reviewer's own `ATM_IDENTITY` and `ATM_TEAM`. CLI
   sign-off files omit `reviewer`. Direct HTTP bodies carry it.
7. Use the default build features with cron off. For web approval, use the
   guide's interactive Argon2id PHC hash command and keep the PHC string in
   operator configuration outside Git.
