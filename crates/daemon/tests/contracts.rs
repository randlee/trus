use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use api_types::contract::{Actor, Clock, ErrorCode, Fault, FirstReview, GroupRequest, TrusRequest};
use api_types::contract_test_support::FakeContractApplication;
use argon2::{Argon2, PasswordHasher, password_hash::SaltString};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use tower::ServiceExt;
use trus_daemon::{
    auth::{ApproverConfig, WebSessions},
    routes::{contract_openapi, contract_routes},
};

const HOST: &str = "127.0.0.1:4177";
const ORIGIN: &str = "http://127.0.0.1:4177";

struct FixedClock(AtomicU64);

impl Clock for FixedClock {
    fn now_seconds(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).unwrap()
}

fn credentials() -> ApproverConfig {
    let salt = SaltString::encode_b64(b"synthetic-test-salt").unwrap();
    let password_hash = Argon2::default()
        .hash_password(b"fixture-password", &salt)
        .unwrap()
        .to_string();
    ApproverConfig {
        name: "fixture-approver".into(),
        password_hash,
    }
}

fn web_app(
    config: Option<ApproverConfig>,
    result: Result<Value, Fault>,
) -> (Router, FakeContractApplication, Arc<FixedClock>) {
    let clock = Arc::new(FixedClock(AtomicU64::new(100)));
    let app = FakeContractApplication::new(result);
    let web = WebSessions::new(config, clock.clone()).unwrap();
    (contract_routes(app.clone(), web).into(), app, clock)
}

fn request(
    method: Method,
    path: &str,
    body: Option<&str>,
    origin: Option<&str>,
    cookie: Option<&str>,
) -> Request<Body> {
    let host = path.parse::<axum::http::Uri>().unwrap();
    let mut builder = Request::builder().method(method).uri(path).header(
        header::HOST,
        host.authority().map_or(HOST, |value| value.as_str()),
    );
    if let Some(origin) = origin {
        builder = builder.header(header::ORIGIN, origin);
    }
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    builder
        .body(Body::from(body.unwrap_or_default().to_owned()))
        .unwrap()
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, 64 * 1024).await.unwrap();
    (
        parts.status,
        parts.headers,
        serde_json::from_slice(&body).unwrap(),
    )
}

fn error_code(result: (StatusCode, HeaderMap, Value), status: StatusCode, code: &str) {
    assert_eq!(result.0, status, "{}", result.2);
    assert_eq!(result.2["ok"], false);
    assert_eq!(result.2["error"]["code"], code);
    assert!(result.1.get(header::SET_COOKIE).is_none());
}

fn login_request(path: &str, origin: Option<&str>, password: &str) -> Request<Body> {
    let login = json!({"name":"fixture-approver","password":password}).to_string();
    request(Method::POST, path, Some(&login), origin, None)
}

async fn sign_in(app: &Router, path: &str, origin: &str, expires_at: u64, secure: bool) -> String {
    let (status, headers, body) =
        send(app, login_request(path, Some(origin), "fixture-password")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({"ok":true,"data":{"name":"fixture-approver","expires_at":expires_at}})
    );
    let raw = headers[header::SET_COOKIE].to_str().unwrap();
    let (cookie, attributes) = raw.split_once("; ").unwrap();
    let token = cookie.strip_prefix("trus_session=").unwrap();
    assert_eq!(URL_SAFE_NO_PAD.decode(token).unwrap().len(), 32);
    assert_eq!(
        attributes,
        if secure {
            "HttpOnly; SameSite=Strict; Path=/trus; Max-Age=28800; Secure"
        } else {
            "HttpOnly; SameSite=Strict; Path=/trus; Max-Age=28800"
        }
    );
    cookie.into()
}

#[tokio::test]
async fn malformed_json_and_query_return_typed_input_errors() {
    let (app, calls, _) = web_app(None, Ok(json!({})));
    for (method, path, body) in [
        (Method::POST, "/trus/types", Some("{")),
        (Method::POST, "/trus/types/review", Some("{}")),
        (Method::POST, "/trus/evidence", Some("{}")),
        (Method::POST, "/trus/types/drop", Some("{}")),
        (Method::GET, "/trus/type?name=Rust::Type", None),
        (Method::GET, "/trus/export?version=0.10&digest=abc", None),
        (Method::GET, "/trus/types?version=1&version=2", None),
        (Method::POST, "/trus/session", Some("{")),
    ] {
        error_code(
            send(&app, request(method, path, body, Some(ORIGIN), None)).await,
            StatusCode::BAD_REQUEST,
            "INPUT_INVALID",
        );
    }
    assert!(calls.calls().is_empty());
}

#[tokio::test]
async fn first_review_binds_the_exact_request_without_a_session() {
    let f = fixture();
    let first: FirstReview = serde_json::from_value(f["first_review"].clone()).unwrap();
    let (app, calls, _) = web_app(None, Ok(f["drop_request"].clone()));
    let (status, _, body) = send(
        &app,
        request(
            Method::POST,
            "/trus/types/review",
            Some(&f["first_review"].to_string()),
            None,
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"ok":true,"data":f["drop_request"]}));
    assert_eq!(calls.calls(), [(TrusRequest::FirstReview(first), None)]);
}

#[tokio::test]
async fn credential_and_origin_failures_issue_no_cookie() {
    let (disabled, _, _) = web_app(None, Ok(json!([])));
    let (app, calls, _) = web_app(Some(credentials()), Ok(json!([])));
    let mut forged = login_request(
        "/trus/session",
        Some("https://127.0.0.1:4177"),
        "fixture-password",
    );
    forged
        .headers_mut()
        .insert("x-forwarded-proto", "https".parse().unwrap());
    for (router, request) in [
        (
            &disabled,
            login_request("/trus/session", Some(ORIGIN), "fixture-password"),
        ),
        (&app, login_request("/trus/session", Some(ORIGIN), "wrong")),
        (
            &app,
            request(
                Method::POST,
                "/trus/session",
                Some(r#"{"name":"wrong","password":"fixture-password"}"#),
                Some(ORIGIN),
                None,
            ),
        ),
        (
            &app,
            login_request("/trus/session", None, "fixture-password"),
        ),
        (
            &app,
            login_request(
                "/trus/session",
                Some("http://127.0.0.1:4178"),
                "fixture-password",
            ),
        ),
        (
            &app,
            login_request(
                "http://example.invalid/trus/session",
                Some("http://example.invalid"),
                "fixture-password",
            ),
        ),
        (&app, forged),
    ] {
        error_code(
            send(router, request).await,
            StatusCode::UNAUTHORIZED,
            "SESSION_REQUIRED",
        );
    }
    assert!(calls.calls().is_empty());
}

#[tokio::test]
async fn groups_require_live_sessions_and_matched_origins_at_the_expiry_boundary() {
    let (app, calls, clock) = web_app(Some(credentials()), Ok(json!([])));
    let cookie = sign_in(&app, "/trus/session", ORIGIN, 28_900, false).await;
    let mut group = fixture()["group_request"].clone();
    for action in ["lock", "unlock", "release"] {
        group["action"] = json!(action);
        let body = group.to_string();
        for (origin, token) in [
            (Some(ORIGIN), None),
            (Some(ORIGIN), Some("trus_session=unknown")),
            (None, Some(cookie.as_str())),
            (Some("http://localhost:4177"), Some(cookie.as_str())),
        ] {
            error_code(
                send(
                    &app,
                    request(Method::POST, "/trus/group", Some(&body), origin, token),
                )
                .await,
                StatusCode::UNAUTHORIZED,
                "SESSION_REQUIRED",
            );
        }
    }
    for (origin, token) in [
        (Some(ORIGIN), None),
        (Some("http://127.0.0.1:4178"), Some(cookie.as_str())),
    ] {
        error_code(
            send(
                &app,
                request(
                    Method::POST,
                    "/trus/group/review",
                    Some(&group.to_string()),
                    origin,
                    token,
                ),
            )
            .await,
            StatusCode::UNAUTHORIZED,
            "SESSION_REQUIRED",
        );
    }
    assert!(calls.calls().is_empty());

    clock.0.store(28_899, Ordering::Relaxed);
    let body = group.to_string();
    let status = send(
        &app,
        request(
            Method::POST,
            "/trus/group",
            Some(&body),
            Some(ORIGIN),
            Some(&cookie),
        ),
    )
    .await
    .0;
    assert_eq!(status, StatusCode::OK);
    let expected: GroupRequest = serde_json::from_value(group.clone()).unwrap();
    assert_eq!(
        calls.calls(),
        [(
            TrusRequest::Transition(expected),
            Some(Actor {
                name: "fixture-approver".into()
            })
        )]
    );

    clock.0.store(28_900, Ordering::Relaxed);
    for action in ["lock", "unlock", "release"] {
        group["action"] = json!(action);
        error_code(
            send(
                &app,
                request(
                    Method::POST,
                    "/trus/group",
                    Some(&group.to_string()),
                    Some(ORIGIN),
                    Some(&cookie),
                ),
            )
            .await,
            StatusCode::UNAUTHORIZED,
            "SESSION_REQUIRED",
        );
    }
    assert_eq!(calls.calls().len(), 1);
}

#[tokio::test]
async fn https_sign_out_revokes_the_token_and_clears_the_secure_cookie() {
    let (app, calls, _) = web_app(Some(credentials()), Ok(json!([])));
    let origin = "https://example.invalid";
    let path = "https://example.invalid/trus/session";
    let cookie = sign_in(&app, path, origin, 28_900, true).await;
    error_code(
        send(
            &app,
            request(Method::DELETE, path, None, None, Some(&cookie)),
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "SESSION_REQUIRED",
    );
    let (status, headers, body) = send(
        &app,
        request(Method::DELETE, path, None, Some(origin), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"ok":true,"data":{"signed_out":true}}));
    assert_eq!(
        headers[header::SET_COOKIE],
        "trus_session=; HttpOnly; SameSite=Strict; Path=/trus; Max-Age=0; Secure"
    );
    error_code(
        send(
            &app,
            request(Method::DELETE, path, None, Some(origin), Some(&cookie)),
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "SESSION_REQUIRED",
    );
    error_code(
        send(
            &app,
            request(
                Method::POST,
                "https://example.invalid/trus/group",
                Some(&fixture()["group_request"].to_string()),
                Some(origin),
                Some(&cookie),
            ),
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "SESSION_REQUIRED",
    );
    assert!(calls.calls().is_empty());
}

#[tokio::test]
async fn typed_application_faults_map_to_contract_status_codes() {
    for (code, status, wire) in [
        (
            ErrorCode::InputInvalid,
            StatusCode::BAD_REQUEST,
            "INPUT_INVALID",
        ),
        (ErrorCode::NotFound, StatusCode::NOT_FOUND, "NOT_FOUND"),
        (ErrorCode::PinMismatch, StatusCode::CONFLICT, "PIN_MISMATCH"),
        (
            ErrorCode::StateConflict,
            StatusCode::CONFLICT,
            "STATE_CONFLICT",
        ),
        (
            ErrorCode::EvidenceRequired,
            StatusCode::CONFLICT,
            "EVIDENCE_REQUIRED",
        ),
        (
            ErrorCode::DependencyUnreleased,
            StatusCode::CONFLICT,
            "DEPENDENCY_UNRELEASED",
        ),
        (
            ErrorCode::SessionRequired,
            StatusCode::UNAUTHORIZED,
            "SESSION_REQUIRED",
        ),
        (
            ErrorCode::Unavailable,
            StatusCode::INTERNAL_SERVER_ERROR,
            "UNAVAILABLE",
        ),
    ] {
        let (app, _, _) = web_app(
            None,
            Err(Fault {
                code,
                message: "fixture fault".into(),
            }),
        );
        let response = send(
            &app,
            request(
                Method::GET,
                "/trus/type?name=Rust::Type&version=0.10",
                None,
                None,
                None,
            ),
        )
        .await;
        error_code(response, status, wire);
    }
}

#[test]
fn state_free_openapi_describes_the_exact_live_routes_and_statuses() {
    let fake = FakeContractApplication::new(Ok(json!({})));
    let web = WebSessions::new(None, Arc::new(FixedClock(AtomicU64::new(0)))).unwrap();
    let live = serde_json::to_value(contract_routes(fake, web).get_openapi()).unwrap();
    let described = serde_json::to_value(contract_openapi()).unwrap();
    assert_eq!(
        live["paths"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        described["paths"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>()
    );
    let expected = [
        ("/trus/types", "post", &["200", "400", "409", "500"][..]),
        ("/trus/types", "get", &["200", "400", "500"]),
        (
            "/trus/types/review",
            "post",
            &["200", "400", "404", "409", "500"],
        ),
        (
            "/trus/evidence",
            "post",
            &["200", "400", "404", "409", "500"],
        ),
        (
            "/trus/types/drop",
            "post",
            &["200", "400", "404", "409", "500"],
        ),
        (
            "/trus/types/comment",
            "post",
            &["200", "400", "401", "404", "409", "500"],
        ),
        (
            "/trus/types/reject",
            "post",
            &["200", "400", "401", "404", "409", "500"],
        ),
        ("/trus/export", "get", &["200", "400", "404", "409", "500"]),
        ("/trus/type", "get", &["200", "400", "404", "500"]),
        ("/trus/history", "get", &["200", "400", "500"]),
        ("/trus/group/review", "post", &["200", "400", "401", "500"]),
        (
            "/trus/group",
            "post",
            &["200", "400", "401", "404", "409", "500"],
        ),
        ("/trus/session", "post", &["200", "400", "401", "500"]),
        ("/trus/session", "delete", &["200", "401", "500"]),
    ];
    let paths = described["paths"].as_object().unwrap();
    assert_eq!(
        paths
            .values()
            .map(|item| item.as_object().unwrap().len())
            .sum::<usize>(),
        expected.len()
    );
    for (path, method, statuses) in expected {
        let operation = &paths[path][method];
        let live_operation = &live["paths"][path][method];
        for field in [
            "description",
            "operationId",
            "parameters",
            "requestBody",
            "responses",
        ] {
            assert_eq!(
                operation[field], live_operation[field],
                "{method} {path} {field}"
            );
        }
        assert_description(operation, path);
        let responses = operation["responses"].as_object().unwrap();
        assert_eq!(responses.len(), statuses.len(), "{method} {path}");
        for status in statuses {
            assert_description(&responses[*status], path);
        }
    }
    for (name, schema) in described["components"]["schemas"].as_object().unwrap() {
        assert_schema_description(schema, name);
    }
}

fn assert_description(value: &Value, name: &str) {
    assert!(
        value["description"]
            .as_str()
            .is_some_and(|text| !text.trim().is_empty()),
        "{name}: {value}"
    );
}

fn assert_schema_description(schema: &Value, name: &str) {
    if schema["description"].is_null()
        && let Some(variants) = schema["oneOf"].as_array()
    {
        for variant in variants.iter().filter(|option| option["type"] != "null") {
            assert_schema_description(variant, name);
        }
        return;
    }
    assert_description(schema, name);
    if let Some(properties) = schema["properties"].as_object() {
        for (property, description) in properties {
            assert_schema_description(description, &format!("{name}.{property}"));
        }
    }
}

#[test]
fn blank_approver_names_fail_at_startup() {
    let config = credentials();
    for name in ["", " \t", "\u{2003}"] {
        let config = ApproverConfig {
            name: name.into(),
            password_hash: config.password_hash.clone(),
        };
        let clock = Arc::new(FixedClock(AtomicU64::new(100)));
        let fault = WebSessions::new(Some(config), clock)
            .err()
            .expect("blank approver");
        assert_eq!(fault.code, ErrorCode::Unavailable);
        assert_eq!(fault.message, "approval sessions are unavailable");
    }
}

#[tokio::test]
async fn authored_typos_fail_before_http_dispatch() {
    let (app, calls, _) = web_app(None, Ok(json!({})));
    for sample in [false, true] {
        let mut input = fixture()["add_request"].clone();
        if sample {
            input["definition"]["samples"][0]["expectd"] = json!("lost");
        } else {
            input["definition"]["layuot"] = json!({"lost":true});
        }
        error_code(
            send(
                &app,
                request(
                    Method::POST,
                    "/trus/types",
                    Some(&input.to_string()),
                    None,
                    None,
                ),
            )
            .await,
            StatusCode::BAD_REQUEST,
            "INPUT_INVALID",
        );
    }
    assert!(calls.calls().is_empty());
}

#[tokio::test]
async fn discussion_routes_keep_agent_comments_separate_from_session_authority() {
    use api_types::contract::{CommentRequest, RejectRequest};

    let (app, calls, clock) = web_app(Some(credentials()), Ok(json!({})));
    let cookie = sign_in(&app, "/trus/session", ORIGIN, 28_900, false).await;
    let pin = fixture()["show_response"]["data"]["pin"].clone();
    let human = json!({"pin":pin,"text":"human note"});
    let agent = json!({"pin":pin,"text":"agent note","submitted_by":"agent@team"});
    let mut decision = json!({
        "target":{"pin":pin,"review_token":"a".repeat(64)},
        "action":"reject","reason":"needs work"
    });
    for (body, origin, cookies, status, code) in [
        (
            &human,
            None,
            None,
            StatusCode::UNAUTHORIZED,
            "SESSION_REQUIRED",
        ),
        (
            &human,
            Some("http://127.0.0.1:4178"),
            Some(cookie.as_str()),
            StatusCode::UNAUTHORIZED,
            "SESSION_REQUIRED",
        ),
        (
            &human,
            Some(ORIGIN),
            Some("trus_session=invalid"),
            StatusCode::UNAUTHORIZED,
            "SESSION_REQUIRED",
        ),
        (
            &agent,
            Some(ORIGIN),
            Some(cookie.as_str()),
            StatusCode::BAD_REQUEST,
            "INPUT_INVALID",
        ),
        (
            &agent,
            None,
            Some("trus_session=invalid"),
            StatusCode::BAD_REQUEST,
            "INPUT_INVALID",
        ),
    ] {
        let req = request(
            Method::POST,
            "/trus/types/comment",
            Some(&body.to_string()),
            origin,
            cookies,
        );
        error_code(send(&app, req).await, status, code);
    }
    let mut malformed = request(
        Method::POST,
        "/trus/types/comment",
        Some(&agent.to_string()),
        None,
        None,
    );
    malformed.headers_mut().insert(
        header::COOKIE,
        axum::http::HeaderValue::from_bytes(b"trus_session=invalid; other=\x80").unwrap(),
    );
    error_code(
        send(&app, malformed).await,
        StatusCode::UNAUTHORIZED,
        "SESSION_REQUIRED",
    );
    for action in ["reject", "withdraw"] {
        decision["action"] = json!(action);
        let mut forged = decision.clone();
        forged["submitted_by"] = json!("agent@team");
        for (body, origin, cookies) in [
            (&forged, Some(ORIGIN), None),
            (
                &decision,
                Some("http://127.0.0.1:4178"),
                Some(cookie.as_str()),
            ),
        ] {
            let req = request(
                Method::POST,
                "/trus/types/reject",
                Some(&body.to_string()),
                origin,
                cookies,
            );
            error_code(
                send(&app, req).await,
                StatusCode::UNAUTHORIZED,
                "SESSION_REQUIRED",
            );
        }
    }
    assert!(calls.calls().is_empty());
    let human_actor = Some(Actor {
        name: "fixture-approver".into(),
    });
    for (body, origin, cookies) in [
        (&human, Some(ORIGIN), Some(cookie.as_str())),
        (&agent, None, None),
    ] {
        let req = request(
            Method::POST,
            "/trus/types/comment",
            Some(&body.to_string()),
            origin,
            cookies,
        );
        assert_eq!(send(&app, req).await.0, StatusCode::OK);
    }
    let mut expected = vec![
        (
            TrusRequest::Comment(serde_json::from_value::<CommentRequest>(human.clone()).unwrap()),
            human_actor.clone(),
        ),
        (
            TrusRequest::Comment(serde_json::from_value::<CommentRequest>(agent).unwrap()),
            None,
        ),
    ];
    for action in ["reject", "withdraw"] {
        decision["action"] = json!(action);
        let req = request(
            Method::POST,
            "/trus/types/reject",
            Some(&decision.to_string()),
            Some(ORIGIN),
            Some(&cookie),
        );
        assert_eq!(send(&app, req).await.0, StatusCode::OK);
        expected.push((
            TrusRequest::Reject(serde_json::from_value::<RejectRequest>(decision.clone()).unwrap()),
            human_actor.clone(),
        ));
    }

    clock.0.store(28_900, Ordering::Relaxed);
    for (path, body) in [
        ("/trus/types/comment", &human),
        ("/trus/types/reject", &decision),
    ] {
        let req = request(
            Method::POST,
            path,
            Some(&body.to_string()),
            Some(ORIGIN),
            Some(&cookie),
        );
        error_code(
            send(&app, req).await,
            StatusCode::UNAUTHORIZED,
            "SESSION_REQUIRED",
        );
    }
    assert_eq!(calls.calls(), expected);
}

#[tokio::test]
async fn discussion_http_preserves_release_fields_and_reports_exact_pin_faults() {
    use api_types::contract::{
        Action, ContractStore, DiscussionEntry, EvidenceInput, EvidenceRequest, ReviewedType,
        TransitionRequest,
    };

    let directory = tempfile::tempdir().unwrap();
    let store = store_sqlite::open(&store_sqlite::OpenConfig::sqlite(
        directory.path().join("discussion.db"),
    ))
    .await
    .unwrap();
    let clock = Arc::new(FixedClock(AtomicU64::new(100)));
    let app = contract_routes(
        service::Contracts::new(store.clone(), clock.clone()),
        WebSessions::new(Some(credentials()), clock).unwrap(),
    )
    .into();
    let cookie = sign_in(&app, "/trus/session", ORIGIN, 28_900, false).await;
    let fixture = fixture();
    let pin = store
        .put_draft(
            serde_json::from_value(fixture["add_request"].clone()).unwrap(),
            1,
        )
        .await
        .unwrap();
    store
        .first_review(
            serde_json::from_value(fixture["first_review"].clone()).unwrap(),
            1,
        )
        .await
        .unwrap();
    let proposed = store.get(&pin.key).await.unwrap();
    let transition = |action, review_token| TransitionRequest {
        group: GroupRequest {
            action,
            selection: vec![ReviewedType {
                pin: pin.clone(),
                review_token,
            }],
        },
        actor: Actor {
            name: "fixture-approver".into(),
        },
        at: 2,
    };
    let locked = store
        .transition(transition(Action::Lock, proposed.review_token))
        .await
        .unwrap()
        .remove(0);
    let mut report: EvidenceRequest =
        serde_json::from_value(fixture["report_request"].clone()).unwrap();
    report.lock_id = locked.lock_id.clone();
    store.record_evidence(report, 3).await.unwrap();
    let ready = store.get(&pin.key).await.unwrap();
    let mut qa: EvidenceRequest = serde_json::from_value(fixture["qa_request"].clone()).unwrap();
    qa.lock_id = locked.lock_id;
    if let EvidenceInput::Qa(ref mut review) = qa.evidence {
        review.evidence_digest = ready.evidence_digest;
    } else {
        panic!("expected QA fixture");
    }
    store.record_evidence(qa, 4).await.unwrap();
    let ready = store.get(&pin.key).await.unwrap();
    let released = store
        .transition(transition(Action::Release, ready.review_token))
        .await
        .unwrap()
        .remove(0);

    let show = || {
        request(
            Method::GET,
            "/trus/type?name=Rust::Type&version=0.10",
            None,
            None,
            None,
        )
    };
    let (_, _, before) = send(&app, show()).await;
    assert!(before["data"].get("discussion").is_none());
    let (_, _, catalogue) = send(&app, request(Method::GET, "/trus/types", None, None, None)).await;
    assert!(catalogue["data"][0].get("current_rejection").is_none());
    let decision = json!({"target":{"pin":pin,"review_token":"f".repeat(64)},"action":"reject","reason":"stale"});
    error_code(
        send(
            &app,
            request(
                Method::POST,
                "/trus/types/reject",
                Some(&decision.to_string()),
                Some(ORIGIN),
                Some(&cookie),
            ),
        )
        .await,
        StatusCode::CONFLICT,
        "STATE_CONFLICT",
    );
    let mut comment = json!({"pin":pin,"text":"release note","submitted_by":"agent@team"});
    comment["pin"]["digest"] = json!("f".repeat(64));
    error_code(
        send(
            &app,
            request(
                Method::POST,
                "/trus/types/comment",
                Some(&comment.to_string()),
                None,
                None,
            ),
        )
        .await,
        StatusCode::CONFLICT,
        "PIN_MISMATCH",
    );
    assert_eq!(send(&app, show()).await.2, before);
    comment["pin"]["digest"] = json!(pin.digest);
    let (status, _, body) = send(
        &app,
        request(
            Method::POST,
            "/trus/types/comment",
            Some(&comment.to_string()),
            None,
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"ok":true,"data":pin.key}));
    let (_, _, mut after) = send(&app, show()).await;
    let entries: Vec<DiscussionEntry> = serde_json::from_value(
        after["data"]
            .as_object_mut()
            .unwrap()
            .remove("discussion")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].pin, released.pin);
    assert_eq!(entries[0].text, "release note");
    assert_eq!(entries[0].at, 100);
    assert_eq!(after, before);
}
