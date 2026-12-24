# Phase A layers and ownership

The product obligation for each planned track is listed in plan.toml. The Rust boundary files for existing crates match the integration scaffold. The dev sprint that introduces a dependency changes its allowlist with the manifest. Planned boundary files reserve ownership for the Python model and Rust wheel binding. Pilot data and serialized scaffold retirement are tracks, without a fictitious crate or facade. The CLI, wheel and scaffold retirement share REQ-TRS-0005 and REQ-TRS-0010 in the cross-module `docs/requirements/` directory. Their tracks name that record directory and each owns a separate boundary file.

| Layer | Module | Owns |
| --- | --- | --- |
| Domain | trus-schema | Entry, sample, rule, layout and version shapes, the store port and canonical digest |
| Outbound | trus-store-sqlite | Read-only published access, SharedDb writer transactions and version storage |
| Outbound | trus-model | Pydantic execution, schema derivation and raw JSON comparison |
| Application | trus-service | Shared project configuration, core operation orchestration, rule evaluation and release decisions |
| Inbound | trus-cli | Command parsing, standard input and output, and Python launch |
| Inbound | trus-wheel | Python packaging and a binding to the shared application |
| Data | trus-pilot | Manufactured model, layout and sample data for the ten approved types |

The consumer owns its serializer and generated tests. The existing daemon and MCP scaffold retain their roles. This core cut defines no new HTTP or MCP exposure.

Scaffold retirement is assigned to the integration cleanup at the tail of Wave 2. It is serialized after all overlapping crate and presentation work. Its scope is removing the sample while retaining the runtime infrastructure. It serves the storage and CLI records shared with the core tracks.
