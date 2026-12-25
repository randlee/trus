//! Shared API and wire types for Trus.

mod cron;
pub use cron::{
    CronAdd, CronId, CronInvokeError, CronJob, CronList, CronOutput, CronSchedule, CronScheduleId,
    CronTimeout,
};

/// Name of the `cron.add` operation.
pub const CRON_ADD: sc_command::OpName = sc_command::OpName::new("cron.add").unwrap();
/// Name of the `cron.list` operation.
pub const CRON_LIST: sc_command::OpName = sc_command::OpName::new("cron.list").unwrap();
/// Name of the `cron.remove` operation.
pub const CRON_REMOVE: sc_command::OpName = sc_command::OpName::new("cron.remove").unwrap();
/// Name of the `cron.enable` operation.
pub const CRON_ENABLE: sc_command::OpName = sc_command::OpName::new("cron.enable").unwrap();
/// Name of the `cron.disable` operation.
pub const CRON_DISABLE: sc_command::OpName = sc_command::OpName::new("cron.disable").unwrap();
/// Name of the `cron.trigger` operation.
pub const CRON_TRIGGER: sc_command::OpName = sc_command::OpName::new("cron.trigger").unwrap();

/// Encodes a request validation failure with the common input error code.
pub fn input_error(cause: &str) -> sc_command::OpError {
    sc_command::OpError::from_code(
        sc_command::ErrorKind::InvalidInput,
        sc_command::CODE_INPUT_INVALID,
        cause,
    )
}

/// Formats a stable code, cause, and recovery for an agent-facing error.
#[must_use]
pub fn agent_line(code: &str, cause: impl std::fmt::Display, recovery: &str) -> String {
    format!("{code} {cause} — {recovery}")
}

/// Type-release contract wire API.
pub mod contract;

/// Test doubles for contract consumers.
#[cfg(feature = "test-support")]
pub mod contract_test_support;
