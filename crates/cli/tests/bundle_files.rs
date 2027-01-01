#[path = "../src/bundle.rs"]
mod bundle;

use api_types::contract::{Pin, TypeKey, digest_bytes};
use serde_json::{Value, json};
use std::path::Path;

fn entry(name: &str, version: &str, bytes: &str) -> (Pin, String) {
    let key = TypeKey {
        name: name.into(),
        version: version.into(),
    };
    let pin = Pin {
        digest: digest_bytes(&key, bytes),
        key,
    };
    (pin, bytes.into())
}
fn index(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path.join("index.json")).unwrap()).unwrap()
}
fn set_index(path: &Path, index: &Value) {
    std::fs::write(path.join("index.json"), serde_json::to_vec(index).unwrap()).unwrap();
}

#[test]
fn bundle_writes_sorted_exact_bytes_and_refuses_existing_output() {
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("bundle");
    let entries = vec![entry("Z", "1", "{\"z\":1}"), entry("A", "2", "{\"a\":2}")];
    bundle::write_bundle(&out, entries.clone()).unwrap();
    let index = index(&out);
    assert_eq!(index["version"], 1);
    assert_eq!(index["types"][0]["pin"]["key"]["name"], "A");
    assert_eq!(index["types"][0]["path"], "types/000001.json");
    assert_eq!(
        std::fs::read(out.join("types/000001.json")).unwrap(),
        b"{\"a\":2}"
    );
    bundle::verify_target(&out).unwrap();
    let before = std::fs::read(out.join("index.json")).unwrap();
    assert!(bundle::write_bundle(&out, entries).is_err());
    assert_eq!(std::fs::read(out.join("index.json")).unwrap(), before);
}

#[test]
fn missing_index_empty_requests_and_invalid_members_fail_closed() {
    let temp = tempfile::tempdir().unwrap();
    let empty = temp.path().join("empty");
    assert!(bundle::write_bundle(&empty, vec![]).is_err());
    assert!(!empty.join("index.json").exists());
    std::fs::create_dir(&empty).unwrap();
    std::fs::create_dir(empty.join("types")).unwrap();
    std::fs::write(empty.join("types/000001.json"), "{}").unwrap();
    assert!(bundle::verify_target(&empty).is_err());
    set_index(&empty, &json!({"version":1,"types":[]}));
    assert!(bundle::verify_target(&empty).is_err());
    let duplicate = entry("A", "1", "{}");
    let out = temp.path().join("dupe");
    assert!(bundle::write_bundle(&out, vec![duplicate.clone(), duplicate]).is_err());
    assert!(!out.join("index.json").exists());
}

#[test]
fn rejects_tampering_missing_duplicate_version_and_traversal() {
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("bundle");
    bundle::write_bundle(&out, vec![entry("A", "1", "{}")]).unwrap();
    let original = index(&out);
    let member = out.join("types/000001.json");
    std::fs::write(&member, b"changed").unwrap();
    assert!(
        bundle::verify_target(&out)
            .unwrap_err()
            .to_string()
            .contains("000001.json")
    );
    std::fs::remove_file(&member).unwrap();
    assert!(bundle::verify_target(&out).is_err());
    std::fs::write(&member, b"{}").unwrap();
    for modified in [
        json!({"version":2,"types":original["types"]}),
        json!({"version":1,"types":[original["types"][0],original["types"][0]]}),
        json!({"version":1,"types":[{"pin":original["types"][0]["pin"],"path":"../outside"}]}),
        json!({"version":1,"types":[{"pin":original["types"][0]["pin"],"path":"types/000002.json"}]}),
        json!({"version":1,"types":[original["types"][0],{"pin":entry("B", "1", "{}").0,"path":"types/000001.json"}]}),
        json!({"version":1,"types":[{"pin":{"key":{"name":"A","version":"1"},"digest":"a".repeat(64)},"path":"types/000001.json"}]}),
    ] {
        set_index(&out, &modified);
        assert!(bundle::verify_target(&out).is_err(), "{modified}");
    }
}

#[test]
fn legacy_definition_requires_adjacent_matching_pin() {
    let temp = tempfile::tempdir().unwrap();
    let definition = temp.path().join("definition.json");
    let (pin, bytes) = entry("A", "1", "{}");
    std::fs::write(&definition, &bytes).unwrap();
    assert!(bundle::verify_target(&definition).is_err());
    std::fs::write(
        temp.path().join("pin.json"),
        serde_json::to_vec(&pin).unwrap(),
    )
    .unwrap();
    bundle::verify_target(&definition).unwrap();
    std::fs::write(&definition, "{ }").unwrap();
    assert!(bundle::verify_target(&definition).is_err());
}

#[cfg(unix)]
#[test]
fn refuses_symlinked_members_and_intermediate_directories() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("bundle");
    bundle::write_bundle(&out, vec![entry("A", "1", "{}")]).unwrap();
    let linked_bundle = temp.path().join("linked-bundle");
    symlink(&out, &linked_bundle).unwrap();
    assert!(bundle::verify_target(&linked_bundle).is_err());
    let member = out.join("types/000001.json");
    std::fs::remove_file(&member).unwrap();
    let target = temp.path().join("000001.json");
    std::fs::write(&target, "{}").unwrap();
    symlink(&target, &member).unwrap();
    assert!(bundle::verify_target(&out).is_err());
    std::fs::remove_file(&member).unwrap();
    std::fs::remove_dir(out.join("types")).unwrap();
    symlink(temp.path(), out.join("types")).unwrap();
    assert!(bundle::verify_target(&out).is_err());
}
