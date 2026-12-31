//! The built-in script library: complete, and careful with the user's own changes.

use ahkcraft_core::library::{sync, SyncReport, FILES};
use ahkcraft_core::{catalog_from_depot, scriptlet_path};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Outcome = Result<(), Box<dyn Error>>;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ahkcraft-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_default()
}

/// The unpacked library lists the scripts of its catalog, no more and no fewer. A script the
/// old bridge had is still at the same place; many of them were retired (docs/LIBRARY_PLAN.md).
#[test]
fn unpacked_library_lists_exactly_its_catalog() -> Outcome {
    let folder = Folder::new("unpack");
    let report = sync(&folder.0, FILES);
    assert_eq!(report.added.len(), FILES.len());

    let recorded: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../fixtures/legacy/bridge_scriptlets.json"))?;
    assert!(!recorded.is_empty());
    let rows = catalog_from_depot(&folder.0)?;
    let found: BTreeMap<_, _> = rows
        .iter()
        .map(|r| (r.id.as_str(), scriptlet_path(&folder.0, &r.id)))
        .collect();
    let catalog: serde_json::Value =
        serde_json::from_str(&read(&folder.0, "scriptlets/metadata.json"))?;
    let named = catalog["plugins"].as_object().ok_or("plugins")?;
    let named: BTreeSet<_> = named.keys().map(String::as_str).collect();
    assert_eq!(found.keys().copied().collect::<BTreeSet<_>>(), named);

    let mut kept = 0;
    for row in &recorded {
        let id = row["id"].as_str().ok_or("id")?;
        let path = row["path"].as_str().ok_or("path")?;
        let relative = path.trim_start_matches("<depot>\\").replace('\\', "/");
        if let Some(place) = found.get(id) {
            assert_eq!(place, &folder.0.join(relative), "{id}");
            kept += 1;
        }
    }
    assert!(kept > 0);
    assert!(rows.iter().all(|r| !r.description.is_empty()));
    Ok(())
}

/// A script without a catalog entry shows the description lines of its header.
#[test]
fn description_falls_back_to_the_script_header() -> Outcome {
    let folder = Folder::new("header");
    let scripts = folder.0.join("scriptlets");
    fs::create_dir_all(&scripts)?;
    fs::write(scripts.join("metadata.json"), "{\"plugins\": {}}")?;
    fs::write(
        scripts.join("a.ahk"),
        "; @description: Counts sheep\n; @description: and goats\n",
    )?;
    let rows = catalog_from_depot(&folder.0)?;
    let found: Vec<_> = rows.iter().map(|r| r.description.as_str()).collect();
    assert_eq!(found, ["Counts sheep and goats"]);
    Ok(())
}

/// An update brings new versions, but never undoes an edit or a deletion.
#[test]
fn update_respects_edits_and_deletions() -> Outcome {
    let folder = Folder::new("update");
    let dir = &folder.0;
    let first: &[(&str, &[u8])] = &[
        ("a.ahk", b"a1"),
        ("s/edited.ahk", b"e1"),
        ("gone.ahk", b"g1"),
    ];
    sync(dir, first);
    fs::write(dir.join("s/edited.ahk"), "mine")?;
    fs::remove_file(dir.join("gone.ahk"))?;
    fs::write(dir.join("own.ahk"), "own")?;

    let next: &[(&str, &[u8])] = &[
        ("a.ahk", b"a2"),
        ("s/edited.ahk", b"e2"),
        ("gone.ahk", b"g2"),
        ("new.ahk", b"n2"),
        ("own.ahk", b"shipped"),
    ];
    let expected = SyncReport {
        added: vec!["new.ahk".into()],
        updated: vec!["a.ahk".into()],
        kept: vec!["s/edited.ahk".into(), "own.ahk".into()],
        deleted: vec!["gone.ahk".into()],
        failed: vec![],
    };
    assert_eq!(sync(dir, next), expected);
    assert_eq!(read(dir, "a.ahk"), "a2");
    assert_eq!(read(dir, "s/edited.ahk"), "mine");
    assert_eq!(read(dir, "own.ahk"), "own");
    assert!(!dir.join("gone.ahk").exists());

    // The next run still knows all of it.
    let again = sync(dir, next);
    assert_eq!((again.added.len(), again.updated.len()), (0, 0));
    assert_eq!(
        (again.kept, again.deleted),
        (expected.kept, expected.deleted)
    );
    Ok(())
}

/// With a damaged list the program cannot tell who changed or deleted a file.
#[test]
fn damaged_list_never_undoes_an_edit_or_deletion() -> Outcome {
    let folder = Folder::new("damaged");
    let dir = &folder.0;
    let (a, b) = ("scriptlets/a.ahk", "scriptlets/b.ahk");
    sync(dir, &[(a, b"a1"), (b, b"b1")]);
    fs::write(dir.join(a), "mine")?;
    fs::remove_file(dir.join(b))?;
    fs::write(dir.join(".ahkcraft-library.json"), "{ broken")?;
    let report = sync(dir, &[(a, b"a2"), (b, b"b2")]);
    assert_eq!(
        (report.kept, report.deleted),
        (vec![a.into()], vec![b.into()])
    );
    assert_eq!(read(dir, a), "mine");
    Ok(())
}

/// A file that cannot be written stops neither the others nor their next update.
#[test]
fn blocked_file_does_not_hold_up_the_rest() -> Outcome {
    let folder = Folder::new("blocked");
    let dir = &folder.0;
    sync(dir, &[("a.ahk", b"a1"), ("c.ahk", b"c1")]);
    // A folder in the place of the script: refused on every system.
    fs::create_dir_all(dir.join("b.ahk"))?;
    let report = sync(dir, &[("a.ahk", b"a2"), ("b.ahk", b"b2"), ("c.ahk", b"c2")]);
    assert_eq!(report.updated, ["a.ahk", "c.ahk"]);
    assert_eq!(report.failed.len(), 1);

    fs::remove_dir(dir.join("b.ahk"))?;
    let report = sync(dir, &[("a.ahk", b"a3"), ("b.ahk", b"b3"), ("c.ahk", b"c3")]);
    assert_eq!(report.updated, ["a.ahk", "c.ahk"]);
    assert_eq!(report.added, ["b.ahk"]);
    Ok(())
}
