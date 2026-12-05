//! Scaffolding the backend's tests share. Nothing here asserts anything.
//!
//! Two rules, both taken from the suites this one sits beside: **a fixture is
//! reached by catalogue name, never by path** — `rigged:deep` is
//! `rigged.deep.rigel2d` on disk because `:` is not a filename on Windows —
//! and a generated workload is written to a scratch directory that is removed
//! with the value that made it.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use rigel_format::Puppet;

/// Where the committed corpus lives. `rigel-fixtures` writes it into
/// `rigel-format`'s test tree, and every suite reads the same files: a second
/// copy would be a second corpus to keep in step.
fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("rigel-format")
        .join("tests")
        .join("fixtures")
}

struct Fixture {
    name: String,
    file: String,
    accepted: bool,
}

fn catalogue() -> &'static Vec<Fixture> {
    static CATALOGUE: OnceLock<Vec<Fixture>> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        let raw = fs::read(fixture_dir().join("catalogue.json")).expect("catalogue.json is read");
        let doc: serde_json::Value = serde_json::from_slice(&raw).expect("catalogue.json is JSON");
        doc["fixtures"]
            .as_array()
            .expect("a fixtures array")
            .iter()
            .map(|entry| Fixture {
                name: entry["name"].as_str().expect("a name").to_owned(),
                file: entry["file"].as_str().expect("a file").to_owned(),
                accepted: entry["expect"].as_str() == Some("accepted"),
            })
            .collect()
    })
}

/// A fixture, loaded by catalogue name.
pub fn puppet(name: &str) -> Puppet {
    let row = catalogue()
        .iter()
        .find(|fixture| fixture.name == name)
        .unwrap_or_else(|| panic!("no fixture named {name:?} in catalogue.json"));
    let path = fixture_dir().join(&row.file);
    match rigel_format::load(&path) {
        Ok(loaded) => loaded.puppet,
        Err(rejection) => panic!("{name} does not load: {rejection}"),
    }
}

/// Every fixture the corpus accepts, by name.
///
/// A refused fixture never reaches a backend — a load that fails produces no
/// puppet to prepare, which is [I4](../../../docs/invariants.md) — so the
/// sweep is over the accepted half.
pub fn rendering_fixtures() -> Vec<String> {
    catalogue()
        .iter()
        .filter(|fixture| fixture.accepted)
        .map(|fixture| fixture.name.clone())
        .collect()
}

/// A generated workload, loaded, with the directory it was written into.
///
/// The directory is removed when the returned value is dropped, so a test that
/// fails leaves nothing behind.
pub fn workload(dimensions: &rigel_workload::Dimensions) -> (Puppet, Scratch) {
    let built = rigel_workload::build(dimensions).expect("the declaration builds");
    let scratch = Scratch::new("rigel-wgpu");
    let path = built
        .write_into(scratch.path())
        .expect("the workload is written");
    match rigel_format::load(&path) {
        Ok(loaded) => (loaded.puppet, scratch),
        Err(rejection) => panic!("the workload does not load: {rejection}"),
    }
}

/// A directory for one test's generated material.
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    pub fn new(label: &str) -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("a scratch directory is made");
        Scratch { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
