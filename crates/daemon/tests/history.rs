use std::sync::{Arc, Mutex};

use api_types::contract::{
    ActivityEvent, ActivityPage, ActivityQuery, Actor, Clock, ContractActivityRead,
    ContractApplication, ErrorCode, Fault, TrusRequest, TrusResponse,
};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;
use trus_daemon::{auth::WebSessions, routes::contract_routes};

struct FixedClock;
impl Clock for FixedClock {
    fn now_seconds(&self) -> u64 {
        100
    }
}

fn sessions() -> WebSessions {
    WebSessions::new(None, Arc::new(FixedClock)).unwrap()
}

#[derive(Clone, Default)]
struct ActivityFeed {
    events: Arc<Mutex<Vec<ActivityEvent>>>,
    calls: Arc<Mutex<Vec<ActivityQuery>>>,
}

impl ContractActivityRead for ActivityFeed {
    async fn activity_page(&self, query: ActivityQuery) -> Result<ActivityPage, Fault> {
        self.calls.lock().unwrap().push(query);
        let events = self.events.lock().unwrap();
        let (before, limit) = query.parts();
        let mut events = events
            .iter()
            .rev()
            .filter(|event| before.is_none_or(|before| event.id.parse::<i64>().unwrap() < before));
        let page: Vec<_> = events.by_ref().take(usize::from(limit)).cloned().collect();
        let next_before = events
            .next()
            .and_then(|_| page.last().map(|event| event.id.clone()));
        Ok(ActivityPage {
            events: page,
            next_before,
        })
    }
}

impl ContractApplication for ActivityFeed {
    async fn handle(&self, request: TrusRequest, actor: Option<Actor>) -> Result<Value, Fault> {
        assert!(actor.is_none());
        let TrusRequest::History(query) = request else {
            panic!("expected activity read")
        };
        Ok(serde_json::to_value(self.activity_page(query).await?).unwrap())
    }
}

async fn get(router: &Router, path: &str) -> (StatusCode, Value) {
    let response = router
        .clone()
        .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn history_keeps_exact_pages_across_a_controlled_append() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../ui/test/history-wire.json")).unwrap();
    let expected: TrusResponse<ActivityPage> =
        serde_json::from_value(fixture["response"].clone()).unwrap();
    let TrusResponse::Ok(page) = expected else {
        panic!("expected fixture page")
    };
    let mut third = page.events[1].clone();
    third.id = "9007199254741002".into();

    let reader = ActivityFeed::default();
    let router = contract_routes(reader.clone(), sessions());
    let openapi = serde_json::to_value(router.get_openapi()).unwrap();
    assert_eq!(
        openapi["paths"]["/trus/history"]["get"]["responses"]["200"]["description"],
        "Activity page"
    );
    let router: Router = router.into();
    assert_eq!(
        get(&router, "/trus/history").await,
        (
            StatusCode::OK,
            json!({"ok":true,"data":{"events":[],"next_before":null}})
        )
    );
    assert_eq!(
        *reader.calls.lock().unwrap(),
        [ActivityQuery::new(None, None).unwrap()]
    );

    reader.events.lock().unwrap().extend([
        third.clone(),
        page.events[1].clone(),
        page.events[0].clone(),
    ]);
    let first_url = format!(
        "/trus/history?before={}&limit={}",
        fixture["request"]["before"].as_str().unwrap(),
        fixture["request"]["limit"]
    );
    let first = get(&router, &first_url).await;
    assert_eq!(first, (StatusCode::OK, fixture["response"].clone()));

    let mut new = page.events[0].clone();
    new.id = "9007199254741005".into();
    reader.events.lock().unwrap().push(new);
    assert_eq!(get(&router, &first_url).await, first);

    let next_url = format!("/trus/history?before={}&limit=2", page.next_before.unwrap());
    assert_eq!(
        get(&router, &next_url).await,
        (
            StatusCode::OK,
            json!({"ok":true,"data":{"events":[third],"next_before":null}})
        )
    );
}

#[tokio::test]
async fn history_refuses_bad_queries_before_calling_the_reader() {
    let reader = ActivityFeed::default();
    let router = contract_routes(reader.clone(), sessions()).into();
    for query in [
        "before=",
        "before=0",
        "before=-1",
        "before=%2B1",
        "before=1e3",
        "before=9223372036854775808",
        "limit=0",
        "limit=101",
        "limit=-1",
        "limit=1.5",
        "limit=65536",
        "limit=1&limit=2",
    ] {
        let (status, body) = get(&router, &format!("/trus/history?{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        let TrusResponse::Error(fault) =
            serde_json::from_value::<TrusResponse<ActivityPage>>(body).unwrap()
        else {
            panic!("expected input fault for {query}");
        };
        assert_eq!(fault.code, ErrorCode::InputInvalid, "{query}");
    }
    assert!(reader.calls.lock().unwrap().is_empty());
}
