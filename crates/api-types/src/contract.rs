//! Type-release wire shapes and application port.

pub use schema::contract::*;
use serde::{Deserialize, Serialize};
use std::future::Future;

/// Credentials submitted to open a session.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
pub struct SignInRequest {
    /// Name within the configured project.
    pub name: String,
    /// Password submitted for verification.
    pub password: String,
}

/// Authenticated identity and session expiration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
pub struct SessionInfo {
    /// Name within the configured project.
    pub name: String,
    /// Session expiration in Unix seconds.
    pub expires_at: u64,
}

/// Internal dispatch input for the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrusRequest {
    Add(AddRequest),
    FirstReview(FirstReview),
    Evidence(EvidenceRequest),
    Drop(DropRequest),
    History(ActivityQuery),
    Comment(CommentRequest),
    Reject(RejectRequest),
    Export(Pin),
    List(Option<String>),
    Show(TypeKey),
    Review(GroupRequest),
    Transition(GroupRequest),
}

/// Dispatch port for type-release requests.
pub trait ContractApplication: Clone + Send + Sync + 'static {
    fn handle(
        &self,
        request: TrusRequest,
        actor: Option<Actor>,
    ) -> impl Future<Output = Result<Json, Fault>> + Send;
}

/// Result of a type-release request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrusResponse<T> {
    Ok(T),
    Error(Fault),
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum WireResponse<T, E> {
    Success { ok: bool, data: T },
    Failure { ok: bool, error: E },
}

impl<T: Serialize> Serialize for TrusResponse<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let wire: WireResponse<&T, &Fault> = match self {
            Self::Ok(data) => WireResponse::Success { ok: true, data },
            Self::Error(error) => WireResponse::Failure { ok: false, error },
        };
        wire.serialize(serializer)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for TrusResponse<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match WireResponse::deserialize(deserializer)? {
            WireResponse::Success { ok: true, data } => Ok(Self::Ok(data)),
            WireResponse::Failure { ok: false, error } => Ok(Self::Error(error)),
            _ => Err(serde::de::Error::custom(
                "response status does not match its payload",
            )),
        }
    }
}
