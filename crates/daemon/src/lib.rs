//! HTTP adapters for the type-release service.
//!
//! `/health` is mounted by sc-runtime and reports process liveness. It does
//! not check the contract database. `GET /ready` probes the configured stores.

#[cfg(all(test, feature = "cron"))]
#[path = "../tests/support/hang_guard.rs"]
mod hang_guard;

#[cfg(feature = "mcp")]
pub mod mcp;
#[cfg(feature = "mcp")]
use mcp::ToolServer as Server;
#[cfg(not(feature = "mcp"))]
type Server = ();

/// Whether this build registers MCP tools.
pub const MCP_ENABLED: bool = cfg!(feature = "mcp");
pub mod auth;
pub mod composition;
pub use composition::start;
#[cfg(feature = "cron")]
pub mod cron;
pub mod observability;
pub mod ops;
pub mod routes;

use std::path::PathBuf;

use sc_error::Error;
use sc_runtime::DaemonConfig;
use sc_transport::AppName;
use serde::Deserialize;

/// Generated application name. cargo-generate fills this from `--name`.
pub const APP_NAME: &str = "trus";

/// Resolves the instance root from configuration or the transport default.
///
/// This does not invent an endpoint or a TCP port.
///
/// # Errors
///
/// Returns the transport error when the instance root cannot be resolved.
pub fn instance_root(config: &AppConfig, app: &AppName) -> Result<PathBuf, Error> {
    if let Some(root) = &config.daemon.transport.instance_root {
        return Ok(root.clone());
    }
    sc_transport::instance_root(app)
}

/// Keeps the service error as the source of the stores closure failure.
///
/// `service` does not depend on `sc-runtime`. The daemon stores closure is the
/// one place that performs this mapping.
#[must_use]
pub fn map_store_open(err: service::StoreOpenError) -> Error {
    Error::internal("opening application stores failed").with_source(err)
}

include!("open/sqlite/sqlite.rs");
