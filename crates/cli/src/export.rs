//! Snapshot exports using the catalogue and exact-pin reads.
use super::{ExportDocument, Method, Pin, Reply, TrusResponse, Value, bundle, request};
use std::{future::Future, path::Path, process::ExitCode};

async fn publish<F, Fut>(state: &str, out: &Path, mut get: F) -> Result<(), String>
where
    F: FnMut(String) -> Fut,
    Fut: Future<Output = Result<Value, String>>,
{
    fn data(value: Value) -> Result<Value, String> {
        match serde_json::from_value::<TrusResponse<Value>>(value).map_err(|e| e.to_string())? {
            TrusResponse::Ok(data) => Ok(data),
            TrusResponse::Error(fault) => Err(super::fault_text(fault, false)),
        }
    }
    let catalogue = data(get("/trus/types".into()).await?)?;
    let rows = catalogue.as_array().ok_or("invalid catalogue response")?;
    let mut entries = Vec::new();
    for row in rows {
        let row_state = row["state"].as_str().ok_or("invalid catalogue state")?;
        if row_state != state {
            continue;
        }
        let pin: Pin = serde_json::from_value(row["pin"].clone()).map_err(|e| e.to_string())?;
        super::validate_pin(&pin).map_err(|e| e.to_string())?;
        let path = super::export_path(&pin);
        let response = get(path)
            .await
            .map_err(|e| format!("{}: {e}", pin.key.name))?;
        let value = data(response).map_err(|e| format!("{}: {e}", pin.key.name))?;
        let document: ExportDocument = serde_json::from_value(value).map_err(|e| e.to_string())?;
        entries.push((pin, document.definition_json));
    }
    if entries.is_empty() {
        return Err(format!("no {state} types to export"));
    }
    bundle::write_bundle(out, entries).map_err(|e| e.to_string())
}

pub async fn run(state: &str, out: &Path, endpoint: Option<&str>) -> ExitCode {
    let result = publish(state, out, |path| async move {
        match request(Method::Get, endpoint, &path, &Value::Null, false).await {
            Ok(Reply::Value(value)) => Ok(value),
            Ok(Reply::Report(_, text)) => Err(text),
            Err(error) => Err(error.to_string()),
        }
    })
    .await;
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::contract::{TypeKey, digest_bytes};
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
        let catalogue =
            json!({"ok":true,"data":[{"pin":pin,"state":"locked"},{"pin":pin2,"state":"locked"}]});
        let good = json!({"ok":true,"data":{"definition_json":text}});
        let missing = json!({"ok":false,"error":{"code":"NOT_FOUND","message":"missing"}});
        let unlocked = json!({"ok":false,"error":{"code":"STATE_CONFLICT","message":"unlocked"}});
        for (last, diagnostic) in [
            (Ok(good.clone()), None),
            (Ok(missing), Some("NOT_FOUND")),
            (Ok(unlocked), Some("STATE_CONFLICT")),
            (Err("transport failed".to_owned()), Some("transport failed")),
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
            let result = publish("locked", &out, |path| {
                paths.borrow_mut().push(path);
                std::future::ready(responses.borrow_mut().pop_front().unwrap())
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
                assert!(result.unwrap_err().contains(diagnostic));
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
            publish("released", &out, |_| std::future::ready(Ok(
                catalogue.clone()
            )))
            .await
            .is_err()
        );
        assert!(!out.join("index.json").exists());
    }
}
