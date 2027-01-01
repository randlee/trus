//! Portable offline export bundles.
use api_types::contract::{Pin, digest_bytes, validate_pin};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// A complete versioned bundle index.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleIndex {
    pub version: u32,
    pub types: Vec<BundleMember>,
}

/// A pinned definition stored at a relative bundle path.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleMember {
    pub pin: Pin,
    pub path: String,
}

/// A bundle cannot be published or verified.
#[derive(Debug)]
pub struct BundleError(String);
impl std::fmt::Display for BundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for BundleError {}

fn failure(path: &Path, reason: impl std::fmt::Display) -> BundleError {
    BundleError(format!("{}: {reason}", path.display()))
}
fn read_file(path: &Path) -> Result<Vec<u8>, BundleError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|e| failure(path, e))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(failure(path, "expected a regular file, not a symlink"));
    }
    std::fs::read(path).map_err(|e| failure(path, e))
}
fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, BundleError> {
    serde_json::from_slice(&read_file(path)?).map_err(|e| failure(path, e))
}
fn check(pin: &Pin, bytes: &[u8], path: &Path) -> Result<(), BundleError> {
    validate_pin(pin).map_err(|e| failure(path, e.message))?;
    let text = std::str::from_utf8(bytes).map_err(|e| failure(path, e))?;
    if digest_bytes(&pin.key, text) != pin.digest {
        return Err(failure(path, "pin does not match definition bytes"));
    }
    Ok(())
}
fn member_name(index: usize) -> String {
    format!("types/{:06}.json", index + 1)
}
fn member_path(root: &Path, index: usize, relative: &str) -> Result<PathBuf, BundleError> {
    if relative != member_name(index) {
        return Err(failure(Path::new(relative), "invalid bundle member path"));
    }
    let directory = root.join("types");
    if std::fs::symlink_metadata(&directory)
        .map_err(|e| failure(&directory, e))?
        .file_type()
        .is_symlink()
    {
        return Err(failure(&directory, "symlink is not allowed"));
    }
    Ok(root.join(relative))
}

/// Writes an index last into a newly created directory.
pub fn write_bundle(out: &Path, mut entries: Vec<(Pin, String)>) -> Result<(), BundleError> {
    if entries.is_empty() {
        return Err(failure(out, "bundle is empty"));
    }
    entries.sort_by(|a, b| a.0.key.cmp(&b.0.key));
    let mut seen = BTreeSet::new();
    for (pin, bytes) in &entries {
        if !seen.insert(&pin.key) {
            return Err(failure(out, "duplicate type key"));
        }
        check(pin, bytes.as_bytes(), out)?;
    }
    std::fs::create_dir(out).map_err(|e| failure(out, e))?;
    let types = out.join("types");
    std::fs::create_dir(&types).map_err(|e| failure(&types, e))?;
    let mut members = Vec::new();
    for (i, (pin, bytes)) in entries.into_iter().enumerate() {
        let path = member_name(i);
        let target = out.join(&path);
        std::fs::write(&target, bytes).map_err(|e| failure(&target, e))?;
        members.push(BundleMember { pin, path });
    }
    let index = out.join("index.json");
    let bytes = serde_json::to_vec(&BundleIndex {
        version: 1,
        types: members,
    })
    .map_err(|e| failure(&index, e))?;
    let temporary = out.join(".index.tmp");
    std::fs::write(&temporary, bytes).map_err(|e| failure(&temporary, e))?;
    std::fs::rename(&temporary, &index).map_err(|e| failure(&index, e))
}

/// Verifies a bundle directory or a legacy definition with adjacent `pin.json`.
pub fn verify_target(path: &Path) -> Result<(), BundleError> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| failure(path, e))?;
    if meta.file_type().is_symlink() {
        return Err(failure(path, "symlink is not allowed"));
    }
    if meta.is_file() {
        let pin_path = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("pin.json");
        return check(&read_json(&pin_path)?, &read_file(path)?, path);
    }
    if !meta.is_dir() {
        return Err(failure(path, "expected a directory or file"));
    }
    let index_path = path.join("index.json");
    let index: BundleIndex = read_json(&index_path)?;
    if index.version != 1 || index.types.is_empty() {
        return Err(failure(&index_path, "invalid version or empty bundle"));
    }
    let mut keys = BTreeSet::new();
    for (i, member) in index.types.into_iter().enumerate() {
        if !keys.insert(member.pin.key.clone()) {
            return Err(failure(&index_path, "duplicate member"));
        }
        let target = member_path(path, i, &member.path)?;
        check(&member.pin, &read_file(&target)?, &target)?;
    }
    Ok(())
}
