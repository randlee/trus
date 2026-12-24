//! In-memory web approval sessions.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use api_types::contract::{Actor, Clock, ErrorCode, Fault, SessionInfo, SignInRequest};
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{TryRngCore, rngs::OsRng};

pub(crate) const SESSION_TTL: u64 = 28_800;

/// Operator-supplied approver identity and Argon2id PHC hash.
pub struct ApproverConfig {
    pub name: String,
    pub password_hash: String,
}

/// Opaque browser session credential.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SessionToken(String);

impl SessionToken {
    pub(crate) fn from_cookie(value: &str) -> Self {
        Self(value.into())
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Shared session state for the additive contract router.
#[derive(Clone)]
pub struct WebSessions(Arc<SessionState>);

struct SessionState {
    config: Option<ApproverConfig>,
    clock: Arc<dyn Clock>,
    active: Mutex<HashMap<SessionToken, u64>>,
}

pub(crate) fn session_required() -> Fault {
    Fault {
        code: ErrorCode::SessionRequired,
        message: "a valid web approval session is required".into(),
    }
}

pub(crate) fn unavailable() -> Fault {
    Fault {
        code: ErrorCode::Unavailable,
        message: "approval sessions are unavailable".into(),
    }
}

impl WebSessions {
    /// Build the session store with optional credentials and an injected clock.
    pub fn new(config: Option<ApproverConfig>, clock: Arc<dyn Clock>) -> Result<Self, Fault> {
        if let Some(config) = &config {
            let hash = PasswordHash::new(&config.password_hash).map_err(|_| unavailable())?;
            if config.name.trim().is_empty()
                || hash.algorithm.as_str() != "argon2id"
                || hash.hash.is_none()
                || hash.salt.is_none()
            {
                return Err(unavailable());
            }
        }
        Ok(Self(Arc::new(SessionState {
            config,
            clock,
            active: Mutex::default(),
        })))
    }

    /// Verify the credentials and issue an eight-hour session.
    pub fn sign_in(&self, input: SignInRequest) -> Result<(SessionToken, SessionInfo), Fault> {
        let config = self.0.config.as_ref().ok_or_else(session_required)?;
        let hash = PasswordHash::new(&config.password_hash).map_err(|_| unavailable())?;
        if Argon2::default()
            .verify_password(input.password.as_bytes(), &hash)
            .is_err()
            || config.name != input.name
        {
            return Err(session_required());
        }
        let mut bytes = [0; 32];
        OsRng
            .try_fill_bytes(&mut bytes)
            .map_err(|_| unavailable())?;
        let token = SessionToken(URL_SAFE_NO_PAD.encode(bytes));
        let now = self.0.clock.now_seconds();
        let expires_at = now.saturating_add(SESSION_TTL);
        let mut active = self.0.active.lock().map_err(|_| unavailable())?;
        active.retain(|_, expiry| *expiry > now);
        let std::collections::hash_map::Entry::Vacant(entry) = active.entry(token.clone()) else {
            return Err(unavailable());
        };
        entry.insert(expires_at);
        Ok((
            token,
            SessionInfo {
                name: config.name.clone(),
                expires_at,
            },
        ))
    }

    /// Revoke a token.
    pub fn sign_out(&self, token: &SessionToken) -> Result<(), Fault> {
        let now = self.0.clock.now_seconds();
        let mut active = self.0.active.lock().map_err(|_| unavailable())?;
        active.retain(|_, expiry| *expiry > now);
        active
            .remove(token)
            .map(|_| ())
            .ok_or_else(session_required)
    }

    /// Resolve the trusted actor for a live token.
    pub fn actor(&self, token: &SessionToken) -> Result<Actor, Fault> {
        let config = self.0.config.as_ref().ok_or_else(session_required)?;
        let now = self.0.clock.now_seconds();
        let mut active = self.0.active.lock().map_err(|_| unavailable())?;
        active.retain(|_, expiry| *expiry > now);
        if !active.contains_key(token) {
            return Err(session_required());
        }
        Ok(Actor {
            name: config.name.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    struct FixedClock;

    impl Clock for FixedClock {
        fn now_seconds(&self) -> u64 {
            100
        }
    }

    #[test]
    fn poisoned_session_store_reports_revocation_failure() {
        let web = WebSessions::new(None, Arc::new(FixedClock)).unwrap();
        let token = SessionToken::from_cookie("controlled-test-token");
        let poisoned = catch_unwind(AssertUnwindSafe(|| {
            let mut active = web.0.active.lock().unwrap();
            active.insert(token.clone(), 200);
            panic!("poison the session lock under test");
        }));
        assert!(poisoned.is_err());
        assert_eq!(web.sign_out(&token).unwrap_err(), unavailable());
        let poisoned = web.0.active.lock().err().expect("poisoned session lock");
        assert_eq!(poisoned.get_ref().get(&token), Some(&200));
    }
}
