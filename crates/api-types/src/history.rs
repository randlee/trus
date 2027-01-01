//! Wire response for the contract activity feed.

pub use schema::contract::{
    ActivityAction, ActivityActor, ActivityCursor, ActivityEvent, ActivityPage, ActivityQuery,
    ActivityTarget, ContractActivityRead,
};

/// HTTP success or fault for an activity page.
pub type ActivityResponse = crate::contract::TrusResponse<ActivityPage>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::TrusResponse;
    use serde_json::Value;

    #[test]
    fn shared_history_fixture_matches_the_wire() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../ui/test/history-wire.json")).unwrap();
        let request = &fixture["request"];
        let query = ActivityQuery::new(request["before"].as_str(), Some(2)).unwrap();
        assert_eq!(query.parts().0.unwrap(), 9_007_199_254_741_005);
        assert_eq!(query.parts().1, request["limit"]);
        let response: ActivityResponse =
            serde_json::from_value(fixture["response"].clone()).unwrap();
        let TrusResponse::Ok(page) = &response else {
            panic!("expected activity page")
        };
        assert_eq!(page.events[0].action, ActivityAction::Release);
        assert_eq!(page.events[0].targets[1].key.name, "Glass");
        assert!(!page.events[0].targets[0].available);
        assert!(page.events[1].actor.is_none());
        assert_eq!(page.next_before, Some(page.events[1].id.clone()));
        assert_eq!(serde_json::to_value(response).unwrap(), fixture["response"]);
        let fault: ActivityResponse = serde_json::from_value(fixture["fault"].clone()).unwrap();
        assert_eq!(serde_json::to_value(fault).unwrap(), fixture["fault"]);
    }
}
