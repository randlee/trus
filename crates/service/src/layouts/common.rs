use sc_command::{ErrorKind, OpError};

/// Failure opening the application database.
#[derive(Debug)]
pub struct StoreOpenError {
    pub code: &'static str,
    pub cause: String,
    pub recovery: &'static str,
    pub detail: String,
}

impl std::fmt::Display for StoreOpenError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&api_types::agent_line(self.code, &self.cause, self.recovery))
    }
}
impl std::error::Error for StoreOpenError {}

/// Checks that this process can reach its configured database.
/// # Errors
/// Returns the mapped store failure if the probe query fails.
pub async fn ready(stores: &Stores) -> Result<(), OpError> {
    stores.check_connectivity().await
}
