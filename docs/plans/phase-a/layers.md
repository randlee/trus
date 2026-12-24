# Phase A layers and ownership

The product obligation for each planned track is listed in plan.toml. The Rust boundary files for existing crates match the integration scaffold. The dev sprint that introduces a dependency changes its allowlist with the manifest. Planned boundary files reserve ownership for the Python model, pilot data and Rust wheel binding. The wheel consumes the shared CLI and wheel record REQ-TRS-0005 in docs/trus-cli/requirements.

| Layer | Module | Owns |
| --- | --- | --- |
| Domain | trus-schema | Entry, sample, rule, layout and version shapes |
| Outbound | trus-store-sqlite | SharedDb transactions and version storage |
| Outbound | trus-model | Pydantic execution, schema derivation and raw JSON comparison |
| Application | trus-service | Core operation orchestration, rule evaluation and release decisions |
| Inbound | trus-cli | Command parsing, standard input and output, repository configuration and Python launch |
| Inbound | trus-wheel | Python packaging and a binding to the shared application |
| Data | trus-pilot | Manufactured model, layout and sample data for the ten approved types |

The consumer owns its serializer and generated tests. The existing daemon and MCP scaffold retain their roles. This core cut defines no new HTTP or MCP exposure.
