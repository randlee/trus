//! Snapshot exports using the catalogue and exact-pin reads.
use super::{
    ExportDocument, Fault, Method, Reply, TrusResponse, Value, bundle, fault_text, local_fault,
    request,
};
use api_types::contract::TypeSummary;
use std::path::Path;

async fn publish(
    state: &str,
    out: &Path,
    mut get: impl AsyncFnMut(String) -> Result<Value, Fault>,
) -> Result<(), Fault> {
    fn data<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, Fault> {
        match serde_json::from_value::<TrusResponse<T>>(value).map_err(local_fault)? {
            TrusResponse::Ok(data) => Ok(data),
            TrusResponse::Error(fault) => Err(Fault {
                code: fault.code,
                message: fault_text(fault, false),
            }),
        }
    }
    let selected = serde_json::from_value(Value::String(state.into())).map_err(local_fault)?;
    let catalogue: Vec<TypeSummary> = data(get("/trus/types".into()).await?)?;
    let mut entries = Vec::new();
    for row in catalogue.into_iter().filter(|row| row.state == selected) {
        let pin = row.pin;
        super::validate_pin(&pin).map_err(local_fault)?;
        let document: ExportDocument =
            get(super::export_path(&pin))
                .await
                .and_then(data)
                .map_err(|fault| Fault {
                    message: format!("{}: {}", pin.key.name, fault.message),
                    ..fault
                })?;
        entries.push((pin, document.definition_json));
    }
    if entries.is_empty() {
        return Err(local_fault(format!("no {state} types to export")));
    }
    bundle::write_bundle(out, entries).map_err(local_fault)
}

pub async fn run(state: &str, out: &Path, endpoint: Option<&str>) -> Result<(), Fault> {
    publish(state, out, async |path| {
        match request(Method::Get, endpoint, &path, &Value::Null, false).await {
            Ok(Reply::Value(value)) => Ok(value),
            Ok(Reply::Report(_, text)) => Err(local_fault(text)),
            Err(error) => Err(local_fault(error)),
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::contract::{Pin, TypeKey, TypeState, digest_bytes};
    use serde_json::json;
    use std::{cell::RefCell, collections::VecDeque};

    #[tokio::test]
    async fn snapshots_and_failures_do_not_publish_an_index() {
        let key = TypeKey {
            name: "Example::Type".into(),
            version: "1.0".into(),
        };
        let text = "{}";
        let pin = Pin {
            digest: digest_bytes(&key, text),
            key,
        };
        let key2 = TypeKey {
            name: "Second".into(),
            version: "1.0".into(),
        };
        let pin2 = Pin {
            digest: digest_bytes(&key2, text),
            key: key2,
        };
        let wire: Value =
            serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).unwrap();
        let mut row: TypeSummary =
            serde_json::from_value(wire["list_response"]["data"][0].clone()).unwrap();
        row.state = TypeState::Locked;
        row.pin = pin.clone();
        let second = TypeSummary {
            pin: pin2.clone(),
            ..row.clone()
        };
        let catalogue = json!(TrusResponse::Ok(vec![row, second]));
        let good = json!({"ok":true,"data":{"definition_json":text}});
        let missing = json!({"ok":false,"error":{"code":"NOT_FOUND","message":"missing"}});
        let unlocked = json!({"ok":false,"error":{"code":"STATE_CONFLICT","message":"unlocked"}});
        for (last, diagnostic) in [
            (Ok(good.clone()), None),
            (Ok(missing), Some("NOT_FOUND")),
            (Ok(unlocked), Some("STATE_CONFLICT")),
            (
                Err(local_fault("transport failed")),
                Some("transport failed"),
            ),
        ] {
            let responses = RefCell::new(VecDeque::from([
                Ok(catalogue.clone()),
                Ok(good.clone()),
                last,
            ]));
            let temp = tempfile::tempdir().unwrap();
            let out = temp.path().join("out");
            if diagnostic.is_some() {
                std::fs::create_dir(&out).unwrap();
                std::fs::write(out.join("sentinel"), b"original").unwrap();
            }
            let paths = RefCell::new(Vec::new());
            let result = publish("locked", &out, async |path| {
                paths.borrow_mut().push(path);
                responses.borrow_mut().pop_front().unwrap()
            })
            .await;
            assert_eq!(
                *paths.borrow(),
                vec![
                    "/trus/types".to_owned(),
                    format!(
                        "/trus/export?name=Example::Type&version=1.0&digest={}",
                        pin.digest
                    ),
                    format!(
                        "/trus/export?name=Second&version=1.0&digest={}",
                        pin2.digest
                    )
                ]
            );
            if let Some(diagnostic) = diagnostic {
                assert!(result.unwrap_err().message.contains(diagnostic));
                assert!(!out.join("index.json").exists());
                assert_eq!(std::fs::read(out.join("sentinel")).unwrap(), b"original");
            } else {
                result.unwrap();
                assert!(out.join("index.json").exists());
                assert!(bundle::verify_target(&out).is_ok());
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let out = temp.path().join("empty");
        assert!(
            publish("released", &out, async |_| Ok(catalogue.clone()))
                .await
                .is_err()
        );
        assert!(!out.join("index.json").exists());
    }
}
