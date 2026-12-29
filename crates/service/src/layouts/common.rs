/// Failure opening the application database.
#[derive(Debug)]
pub struct StoreOpenError {
    pub code: &'static str,
    pub cause: String,
    pub recovery: &'static str,
}

/// Checks that this process can reach its configured database.
/// # Errors
/// Returns the mapped store failure if the probe query fails.
pub async fn ready(stores: &Stores) -> Result<(), sc_error::Error> {
    stores.check_connectivity().await
}

impl std::fmt::Display for StoreOpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} — {}", self.code, self.cause, self.recovery)
    }
}
impl std::error::Error for StoreOpenError {}
