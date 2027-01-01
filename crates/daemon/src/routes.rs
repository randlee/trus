//! Project router composition and the store readiness probe.

use axum::{extract::State, routing::get};
use sc_command::Envelope;
use service::Stores;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

/// Adds the store readiness probe to the registered operation routes.
///
/// The runtime mounts the process health probe and OpenAPI endpoints.
pub fn router(stores: Stores, built_http: OpenApiRouter) -> OpenApiRouter {
    let readiness = OpenApiRouter::with_openapi(ready_openapi())
        .route("/ready", get(ready_route))
        .with_state(stores);
    built_http.merge(readiness)
}

pub(crate) fn ready_openapi() -> utoipa::openapi::OpenApi {
    ReadyApi::openapi()
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
struct ReadyBody {
    /// Whether the configured stores can answer queries.
    status: &'static str,
}

#[derive(OpenApi)]
#[openapi(paths(ready_route))]
struct ReadyApi;

/// Probes store readiness. This is a diagnostic route, without an MCP tool or CLI command.
#[utoipa::path(
    get,
    path = "/ready",
    description = "Probes the configured stores. This diagnostic has no MCP tool or CLI command.",
    responses((status = 200, description = "Stores are reachable", body = Envelope<ReadyBody>))
)]
async fn ready_route(State(stores): State<Stores>) -> Envelope<ReadyBody> {
    Envelope::from(
        service::ready(&stores)
            .await
            .map(|()| ReadyBody { status: "ready" }),
    )
}

use std::net::IpAddr;

use api_types::contract::{
    AddRequest, CommentRequest, ContractApplication, DropRequest, ErrorCode, EvidenceRequest,
    ExportDocument, Fault, FirstReview, GroupRequest, GroupReview, Pin, RejectRequest, SessionInfo,
    SignInRequest, StoredType, TrusRequest, TrusResponse, TypeKey, TypeSummary,
};
use api_types::history::{ActivityPage, ActivityQuery};
use axum::{
    Json,
    extract::{
        OriginalUri, Query,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header, uri::Authority},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::routes;

use crate::auth::{SESSION_TTL, SessionToken, WebSessions, session_required, unavailable};

#[derive(Clone)]
struct ContractState<A> {
    application: A,
    web: WebSessions,
}

/// A successful type-release response.
#[derive(serde::Serialize, ToSchema)]
struct ContractSuccess<T> {
    /// Whether the operation succeeded.
    ok: bool,
    /// Result of the operation.
    data: T,
}

/// A successful type-release response with an ordered result list.
#[derive(serde::Serialize, ToSchema)]
struct ContractList<T> {
    /// Whether the operation succeeded.
    ok: bool,
    /// Results in the operation's defined order.
    data: Vec<T>,
}

/// A failed type-release response.
#[derive(serde::Serialize, ToSchema)]
struct ContractFailure {
    /// Whether the operation succeeded.
    ok: bool,
    /// Machine-readable fault and message.
    error: Fault,
}

fn fault_response(error: Fault) -> Response {
    let status = match error.code {
        ErrorCode::InputInvalid => StatusCode::BAD_REQUEST,
        ErrorCode::NotFound => StatusCode::NOT_FOUND,
        ErrorCode::SessionRequired => StatusCode::UNAUTHORIZED,
        ErrorCode::Unavailable => StatusCode::INTERNAL_SERVER_ERROR,
        ErrorCode::PinMismatch
        | ErrorCode::StateConflict
        | ErrorCode::EvidenceRequired
        | ErrorCode::DependencyUnreleased => StatusCode::CONFLICT,
    };
    (status, Json(TrusResponse::<()>::Error(error))).into_response()
}

fn bad_input(message: String) -> Response {
    fault_response(Fault {
        code: ErrorCode::InputInvalid,
        message,
    })
}

async fn dispatch<A: ContractApplication>(
    application: A,
    request: TrusRequest,
    actor: Option<api_types::contract::Actor>,
) -> Response {
    match application.handle(request, actor).await {
        Ok(data) => Json(TrusResponse::Ok(data)).into_response(),
        Err(error) => fault_response(error),
    }
}

macro_rules! authoring_route {
    ($handler:ident, $path:literal, $description:literal, $request:ty, $result:ty, $variant:ident $(, $status:literal => $reason:literal)*) => {
        #[utoipa::path(post, path = $path, description = $description, request_body = $request,
            responses((status = 200, description = "Operation succeeded", body = ContractSuccess<$result>),
                (status = 400, description = "Invalid request", body = ContractFailure),
                $((status = $status, description = $reason, body = ContractFailure),)*
                (status = 500, description = "Operation unavailable", body = ContractFailure)))]
        async fn $handler<A: ContractApplication>(
            State(state): State<ContractState<A>>,
            payload: Result<Json<$request>, JsonRejection>,
        ) -> Response {
            match payload {
                Ok(Json(input)) => dispatch(state.application, TrusRequest::$variant(input), None).await,
                Err(rejection) => bad_input(rejection.body_text()),
            }
        }
    };
}

authoring_route!(
    add_type,
    "/trus/types",
    "Submit a draft type definition.",
    AddRequest,
    Pin,
    Add,
    409 => "Type state conflict"
);
authoring_route!(
    first_review,
    "/trus/types/review",
    "Submit a first review of an exact pin.",
    FirstReview,
    TypeKey,
    FirstReview,
    404 => "Type version not found", 409 => "Pin or state conflict"
);
authoring_route!(
    add_evidence,
    "/trus/evidence",
    "Submit evidence for an exact lock.",
    EvidenceRequest,
    TypeKey,
    Evidence,
    404 => "Type version not found", 409 => "Pin, state, or evidence conflict"
);
authoring_route!(
    drop_type,
    "/trus/types/drop",
    "Drop an unlocked type version.",
    DropRequest,
    TypeKey,
    Drop,
    404 => "Type version not found", 409 => "Type state conflict"
);

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct TypeQuery {
    /// Name of the type.
    name: String,
    /// Exact version label.
    version: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ExportQuery {
    /// Name of the type.
    name: String,
    /// Exact version label.
    version: String,
    /// Digest of the pinned definition.
    digest: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListQuery {
    /// Restrict the catalogue to an exact version label.
    version: Option<String>,
}

macro_rules! read_route {
    ($handler:ident, $path:literal, $description:literal, $query:ty, $result:ty, $convert:expr $(, $status:literal => $reason:literal)*) => {
        #[utoipa::path(get, path = $path, description = $description, params($query),
            responses((status = 200, description = "Operation succeeded", body = $result),
                (status = 400, description = "Invalid query", body = ContractFailure),
                $((status = $status, description = $reason, body = ContractFailure),)*
                (status = 500, description = "Operation unavailable", body = ContractFailure)))]
        async fn $handler<A: ContractApplication>(
            State(state): State<ContractState<A>>,
            payload: Result<Query<$query>, QueryRejection>,
        ) -> Response {
            match payload {
                Ok(Query(input)) => dispatch(state.application, ($convert)(input), None).await,
                Err(rejection) => bad_input(rejection.body_text()),
            }
        }
    };
}

read_route!(
    list_types,
    "/trus/types",
    "List type versions.",
    ListQuery,
    ContractList<TypeSummary>,
    |query: ListQuery| TrusRequest::List(query.version)
);
read_route!(
    show_type,
    "/trus/type",
    "Read a stored type version.",
    TypeQuery,
    ContractSuccess<StoredType>,
    |query: TypeQuery| TrusRequest::Show(TypeKey {
        name: query.name,
        version: query.version
    }),
    404 => "Type version not found"
);
read_route!(
    export_type,
    "/trus/export",
    "Export the canonical definition of a pinned type.",
    ExportQuery,
    ContractSuccess<ExportDocument>,
    |query: ExportQuery| TrusRequest::Export(Pin {
        key: TypeKey {
            name: query.name,
            version: query.version
        },
        digest: query.digest,
    }),
    404 => "Type version not found", 409 => "Pin or state conflict"
);

fn matched_origin(uri: &Uri, headers: &HeaderMap) -> Result<bool, Fault> {
    let scheme = uri.scheme_str().unwrap_or("http");
    let host: Authority = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .ok_or_else(session_required)?;
    let origin: Authority = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix(&format!("{scheme}://")))
        .and_then(|value| value.parse().ok())
        .ok_or_else(session_required)?;
    let secure = scheme == "https";
    let port = if secure { 443 } else { 80 };
    let effective_port = |authority: &Authority| {
        if authority.as_str() == authority.host() {
            Some(port)
        } else {
            authority.port_u16()
        }
    };
    let requested_port = effective_port(&host).ok_or_else(session_required)?;
    let loopback = host.host().eq_ignore_ascii_case("localhost")
        || host
            .host()
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback());
    if (secure || (scheme == "http" && loopback))
        && !origin.as_str().contains('@')
        && !host.as_str().contains('@')
        && host.host().eq_ignore_ascii_case(origin.host())
        && effective_port(&origin) == Some(requested_port)
    {
        Ok(secure)
    } else {
        Err(session_required())
    }
}

fn session_token(headers: &HeaderMap) -> Result<SessionToken, Fault> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|part| {
            part.trim()
                .strip_prefix("trus_session=")
                .map(SessionToken::from_cookie)
        })
        .ok_or_else(session_required)
}

fn set_cookie<T: serde::Serialize>(data: T, value: &str, age: u64, secure: bool) -> Response {
    let secure = if secure { "; Secure" } else { "" };
    let cookie = format!(
        "trus_session={value}; HttpOnly; SameSite=Strict; Path=/trus; Max-Age={age}{secure}"
    );
    match HeaderValue::from_str(&cookie) {
        Ok(cookie) => {
            ([(header::SET_COOKIE, cookie)], Json(TrusResponse::Ok(data))).into_response()
        }
        Err(_) => fault_response(Fault {
            code: ErrorCode::Unavailable,
            message: "session cookie unavailable".into(),
        }),
    }
}

macro_rules! session_route {
    ($handler:ident, $path:literal, $description:literal, $request:ty, $invalid:literal, $result:ty, $variant:ident $(, $status:literal => $reason:literal)*) => {
        #[utoipa::path(post, path = $path, description = $description, request_body = $request,
            responses((status = 200, description = "Operation succeeded", body = $result),
                (status = 400, description = $invalid, body = ContractFailure),
                (status = 401, description = "Approval session required", body = ContractFailure),
                $((status = $status, description = $reason, body = ContractFailure),)*
                (status = 500, description = "Operation unavailable", body = ContractFailure)))]
        async fn $handler<A: ContractApplication>(
            State(state): State<ContractState<A>>,
            OriginalUri(uri): OriginalUri,
            headers: HeaderMap,
            payload: Result<Json<$request>, JsonRejection>,
        ) -> Response {
            let actor = matched_origin(&uri, &headers).and_then(|_| state.web.actor(&session_token(&headers)?));
            match (actor, payload) {
                (Err(error), _) => fault_response(error),
                (_, Err(rejection)) => bad_input(rejection.body_text()),
                (Ok(actor), Ok(Json(input))) => dispatch(state.application, TrusRequest::$variant(input), Some(actor)).await,
            }
        }
    };
}

session_route!(
    review_group,
    "/trus/group/review",
    "Review a group selection.",
    GroupRequest,
    "Invalid group",
    ContractSuccess<GroupReview>,
    Review
);
session_route!(
    transition_group,
    "/trus/group",
    "Apply an authenticated group transition.",
    GroupRequest,
    "Invalid group",
    ContractList<StoredType>,
    Transition,
    404 => "Type version not found", 409 => "Group is no longer eligible"
);

session_route!(
    reject_type,
    "/trus/types/reject",
    "Reject an exact Proposed pin or withdraw its rejection as the signed-in approver.",
    RejectRequest,
    "Invalid decision",
    ContractSuccess<StoredType>,
    Reject,
    404 => "Type version not found", 409 => "Pin or state conflict"
);

#[utoipa::path(post, path = "/trus/types/comment",
    description = "Append an exact-pin comment with a same-origin session or an explicit agent identity.",
    request_body = CommentRequest,
    responses((status = 200, description = "Comment recorded", body = ContractSuccess<TypeKey>),
        (status = 400, description = "Invalid comment or mixed identity", body = ContractFailure),
        (status = 401, description = "Approval session required", body = ContractFailure),
        (status = 404, description = "Type version not found", body = ContractFailure),
        (status = 409, description = "Pin mismatch", body = ContractFailure),
        (status = 500, description = "Operation unavailable", body = ContractFailure)))]
async fn comment_type<A: ContractApplication>(
    State(state): State<ContractState<A>>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    payload: Result<Json<CommentRequest>, JsonRejection>,
) -> Response {
    let input = match payload {
        Ok(Json(input)) => input,
        Err(rejection) => return bad_input(rejection.body_text()),
    };
    let token = session_token(&headers);
    let actor = if input.submitted_by.is_some() {
        if headers
            .get_all(header::COOKIE)
            .iter()
            .any(|value| value.to_str().is_err())
        {
            return fault_response(session_required());
        }
        if token.is_ok() {
            return bad_input("comment cannot use both session and submitted identity".into());
        }
        None
    } else {
        match matched_origin(&uri, &headers).and_then(|_| state.web.actor(&token?)) {
            Ok(actor) => Some(actor),
            Err(error) => return fault_response(error),
        }
    };
    dispatch(state.application, TrusRequest::Comment(input), actor).await
}

#[utoipa::path(post, path = "/trus/session", description = "Sign in as the configured approver.",
    request_body = SignInRequest,
    responses((status = 200, description = "Session issued", body = ContractSuccess<SessionInfo>),
        (status = 400, description = "Invalid credentials body", body = ContractFailure),
        (status = 401, description = "Approval credentials required", body = ContractFailure),
        (status = 500, description = "Session unavailable", body = ContractFailure)))]
async fn sign_in<A: ContractApplication>(
    State(state): State<ContractState<A>>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    payload: Result<Json<SignInRequest>, JsonRejection>,
) -> Response {
    match (matched_origin(&uri, &headers), payload) {
        (Err(error), _) => fault_response(error),
        (_, Err(rejection)) => bad_input(rejection.body_text()),
        (Ok(secure), Ok(Json(input))) => {
            match tokio::task::spawn_blocking(move || state.web.sign_in(input)).await {
                Ok(Ok((token, info))) => set_cookie(info, token.as_str(), SESSION_TTL, secure),
                Ok(Err(error)) => fault_response(error),
                Err(_) => fault_response(unavailable()),
            }
        }
    }
}

/// Result of revoking an approval session.
#[derive(serde::Serialize, ToSchema)]
struct SignedOut {
    /// Whether the approval session was revoked.
    signed_out: bool,
}

#[utoipa::path(delete, path = "/trus/session", description = "Revoke the current approval session.",
    responses((status = 200, description = "Session revoked", body = ContractSuccess<SignedOut>),
        (status = 401, description = "Approval session required", body = ContractFailure),
        (status = 500, description = "Session unavailable", body = ContractFailure)))]
async fn sign_out<A: ContractApplication>(
    State(state): State<ContractState<A>>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    match matched_origin(&uri, &headers).and_then(|secure| {
        state.web.sign_out(&session_token(&headers)?)?;
        Ok(secure)
    }) {
        Ok(secure) => set_cookie(SignedOut { signed_out: true }, "", 0, secure),
        Err(error) => fault_response(error),
    }
}

#[derive(Clone)]
struct HistoryState<A>(A);

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct HistoryQuery {
    /// Exclusive positive decimal event ID.
    before: Option<String>,
    /// Page size from 1 through 100. Defaults to 50.
    #[param(minimum = 1, maximum = 100)]
    limit: Option<u16>,
}

#[utoipa::path(get, path = "/trus/history",
    description = "List committed contract activity, newest first.",
    params(HistoryQuery),
    responses((status = 200, description = "Activity page", body = ContractSuccess<ActivityPage>),
        (status = 400, description = "Invalid history query", body = ContractFailure),
        (status = 500, description = "Activity unavailable", body = ContractFailure)))]
async fn history_page<A: ContractApplication>(
    State(HistoryState(application)): State<HistoryState<A>>,
    query: Result<Query<HistoryQuery>, QueryRejection>,
) -> Response {
    let input = match query {
        Ok(Query(input)) => input,
        Err(error) => return bad_input(error.body_text()),
    };
    let query = match ActivityQuery::new(input.before.as_deref(), input.limit) {
        Ok(query) => query,
        Err(fault) => return fault_response(fault),
    };
    dispatch(application, TrusRequest::History(query), None).await
}

/// Constructs the public History read for an activity-capable service.
pub fn history_routes<A: ContractApplication>(application: A) -> OpenApiRouter {
    OpenApiRouter::new()
        .routes(routes!(history_page))
        .with_state(HistoryState(application))
}

pub(crate) fn history_openapi() -> utoipa::openapi::OpenApi {
    #[derive(OpenApi)]
    #[openapi(paths(history_page))]
    struct HistoryApi;
    HistoryApi::openapi()
}

macro_rules! contract_endpoints {
    ($($handler:ident),+ $(,)?) => {
        /// Construct the additive type-release router.
        pub fn contract_routes<A: ContractApplication>(application: A, web: WebSessions) -> OpenApiRouter {
            OpenApiRouter::new()
                $(.routes(routes!($handler)))+
                .with_state(ContractState { application, web })
        }

        /// Describe the additive routes without constructing application or session state.
        pub fn contract_openapi() -> utoipa::openapi::OpenApi {
            #[derive(OpenApi)]
            #[openapi(paths($($handler),+))]
            struct ContractApi;
            ContractApi::openapi()
        }
    };
}

contract_endpoints!(
    add_type,
    first_review,
    add_evidence,
    drop_type,
    comment_type,
    reject_type,
    list_types,
    show_type,
    export_type,
    review_group,
    transition_group,
    sign_in,
    sign_out,
);
