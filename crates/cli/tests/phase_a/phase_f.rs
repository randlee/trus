use super::{NOW, Running};
use api_types::contract::{Pin, TypeState};
use serde_json::{Value, json};

#[tokio::test]
async fn comments_and_rejection_history_follow_exact_pins_through_correction() {
    let f = Running::start().await;
    let pin = f.add(&f.add_request("Rust::Discussion", "1.0"));
    let comment = "Keep this input note; punctuation is exact.";
    let path = f._temp.path().join("comment.txt");
    std::fs::write(&path, comment).expect("comment text");
    let output = f.cli(
        &[
            "comment",
            &pin.key.name,
            "--version",
            &pin.key.version,
            "--digest",
            &pin.digest,
            "--file",
            path.to_str().expect("comment path"),
        ],
        Some(("build-agent", "trus")),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let shown = f.cli(
        &["show", &pin.key.name, "--version", &pin.key.version],
        None,
    );
    let shown: Value = serde_json::from_slice(&shown.stdout).expect("show response");
    let saved_comment = &shown["data"]["discussion"][0];
    assert_eq!(saved_comment["text"], comment);
    assert_eq!(saved_comment["pin"]["digest"], pin.digest);
    assert_eq!(saved_comment["author"]["name"], "build-agent@trus");
    assert_eq!(saved_comment["author"]["attribution"], "submitted");
    assert_eq!(saved_comment["at"], NOW);

    let mut correction = f.add_request(&pin.key.name, &pin.key.version);
    correction.definition.samples[0].source = "corrected-sample.json".into();
    correction.if_draft_digest = None;
    let definition = f.write(
        "correction.json",
        &serde_json::to_value(correction).expect("correction"),
    );
    let corrected = f.cli(
        &[
            "add",
            &pin.key.name,
            "--definition",
            definition.to_str().expect("definition path"),
            "--if-draft-digest",
            &pin.digest,
        ],
        None,
    );
    assert!(
        corrected.status.success(),
        "{}",
        String::from_utf8_lossy(&corrected.stderr)
    );
    let corrected: Value =
        serde_json::from_slice(&corrected.stdout).expect("corrected pin response");
    let corrected_pin: Pin =
        serde_json::from_value(corrected["data"].clone()).expect("corrected pin");
    assert_ne!(corrected_pin.digest, pin.digest);
    f.review(&corrected_pin, "reviewer", "trus");

    let cookie = f.login().await;
    let proposed = f.show(&pin.key).await;
    assert_eq!(proposed.state, TypeState::Proposed);
    let reason = "Reject this result; correct the sample.";
    let reject = f
        .http
        .post(format!("{}/trus/types/reject", f.url()))
        .header("origin", f.url())
        .header("cookie", &cookie)
        .json(&json!({"target":{"pin":corrected_pin,"review_token":proposed.review_token},"action":"reject","reason":reason}))
        .send()
        .await
        .expect("reject request");
    assert!(reject.status().is_success());
    let rejected = f.show(&pin.key).await;
    assert_eq!(rejected.state, TypeState::Draft);
    let withdrawal_reason = "Correction is ready; restore review.";
    let withdraw = f
        .http
        .post(format!("{}/trus/types/reject", f.url()))
        .header("origin", f.url())
        .header("cookie", &cookie)
        .json(&json!({"target":{"pin":corrected_pin,"review_token":rejected.review_token},"action":"withdraw","reason":withdrawal_reason}))
        .send()
        .await
        .expect("withdraw request");
    assert!(withdraw.status().is_success());
    let withdrawn = f.show(&pin.key).await;
    assert_eq!(withdrawn.state, TypeState::Draft);
    assert_eq!(withdrawn.discussion.len(), 3);
    let summaries: Value = f
        .http
        .get(format!("{}/trus/types", f.url()))
        .send()
        .await
        .expect("catalogue request")
        .json()
        .await
        .expect("catalogue response");
    assert!(
        summaries["data"]
            .as_array()
            .expect("types")
            .iter()
            .any(|row| {
                row["pin"]["digest"] == corrected_pin.digest && row["current_rejection"].is_null()
            })
    );

    let withdrawn = f.show(&pin.key).await;
    assert_eq!(withdrawn.pin, corrected_pin);
    assert_eq!(withdrawn.state, TypeState::Draft);
    assert_eq!(withdrawn.discussion.len(), 3);
    let earlier = withdrawn
        .discussion
        .iter()
        .find(|entry| entry.text == comment)
        .expect("earlier-pin comment retained");
    assert_eq!(earlier.pin.digest, pin.digest);
    assert_eq!(earlier.author.name, "build-agent@trus");
    assert_eq!(
        earlier.author.attribution,
        api_types::contract::AuthorAttribution::Submitted
    );
    assert!(
        withdrawn
            .discussion
            .iter()
            .any(|entry| entry.text == reason)
    );
    assert!(
        withdrawn
            .discussion
            .iter()
            .any(|entry| entry.text == withdrawal_reason)
    );
    assert_eq!(
        withdrawn.discussion.last().expect("withdrawal entry").at,
        NOW
    );
    f.daemon.shutdown().await.expect("daemon shutdown");
}
