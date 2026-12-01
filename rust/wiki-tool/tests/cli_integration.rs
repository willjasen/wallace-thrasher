use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_PROJECT_ID: AtomicU64 = AtomicU64::new(0);

struct TestProject {
    root: PathBuf,
}

impl TestProject {
    fn new() -> Self {
        let nonce = NEXT_PROJECT_ID.fetch_add(1, Ordering::Relaxed);
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let root = std::env::temp_dir().join(format!(
            "wiki-tool-cli-test-{}-{}-{}",
            std::process::id(),
            millis,
            nonce
        ));

        fs::create_dir_all(root.join("python")).unwrap();
        fs::create_dir_all(root.join("jekyll/assets/json")).unwrap();
        fs::write(
            root.join("python/wiki_scrape_and_merge.py"),
            "# test project marker\n",
        )
        .unwrap();
        fs::write(
            root.join("jekyll/assets/json/data.json"),
            serde_json::to_vec_pretty(&json!({
                "Albums": [{
                    "Album": "Test Album",
                    "Album_Slug": "test-album",
                    "Tracks": [{
                        "Track_Title": "Test Track",
                        "Track_Slug": "test-track",
                        "Track_JSONPath": "test-track.json"
                    }]
                }]
            }))
            .unwrap(),
        )
        .unwrap();

        Self { root }
    }

    fn write(&self, relative: impl AsRef<Path>, value: &Value) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    }

    fn write_text(&self, relative: impl AsRef<Path>, text: &str) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    fn read_json(&self, relative: impl AsRef<Path>) -> Value {
        serde_json::from_slice(&fs::read(self.root.join(relative)).unwrap()).unwrap()
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_wiki-tool"))
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap()
    }

    fn success(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "command {args:?} failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn snapshot_file(project: &TestProject, snapshot: &str, track: &str) -> PathBuf {
    project
        .root
        .join("analysis/wiki/scrapes")
        .join(snapshot)
        .join("test-album")
        .join(format!("{track}.json"))
}

fn test_cache(project: &TestProject, snapshot: &str) {
    project.write(
        snapshot_file(project, snapshot, "test-track").strip_prefix(&project.root).unwrap(),
        &json!({
            "album_slug": "test-album",
            "track_slug": "test-track",
            "track_title": "Test Track",
            "wiki_title": "Test Track",
            "wiki_pageid": 123,
            "wiki_revision_id": 456,
            "wiki_revision_timestamp": "2026-01-01T00:00:00Z",
            "wiki_url": "https://example.test/Test_Track",
            "transcript": [["LPC", "Hello"]],
            "scrape_status": "transcript_parsed",
            "transcript_incomplete": false,
            "parser": "table"
        }),
    );
}

#[test]
fn snapshot_selection_and_invalid_snapshot_handling_are_isolated() {
    let project = TestProject::new();
    for snapshot in ["1775667781000-alpha", "1775667782000-beta"] {
        fs::create_dir_all(project.root.join("analysis/wiki/scrapes").join(snapshot)).unwrap();
    }
    project.write_text("analysis/wiki/latest-scrape", "1775667781000-alpha");

    let listed = project.success(&["list-snapshots"]);
    assert!(listed.contains("1775667781000-alpha"));
    assert!(listed.contains("1775667782000-beta"));
    assert!(listed.contains("← latest"));

    project.success(&["use", "1775667782000-beta"]);
    assert_eq!(
        fs::read_to_string(project.root.join("analysis/wiki/latest-scrape")).unwrap(),
        "1775667782000-beta"
    );

    let invalid = project.run(&["use", "../outside"]);
    assert!(!invalid.status.success());
    assert!(
        String::from_utf8_lossy(&invalid.stderr).contains("13-digit Unix timestamp")
            || String::from_utf8_lossy(&invalid.stderr).contains("Invalid snapshot")
    );
}

#[test]
fn scrape_creates_a_snapshot_without_network_for_an_empty_filter() {
    let project = TestProject::new();
    let snapshot = "1775667783000-scrape";
    let stdout = project.success(&[
        "scrape",
        "--snapshot",
        snapshot,
        "--album",
        "no-such-album",
    ]);

    assert!(stdout.contains(&format!("Snapshot: {snapshot}")));
    assert!(stdout.contains("Done"));
    assert!(project.root.join("analysis/wiki/scrapes").join(snapshot).is_dir());
    assert_eq!(
        fs::read_to_string(project.root.join("analysis/wiki/latest-scrape")).unwrap(),
        snapshot
    );
}

#[test]
fn migrate_copies_legacy_cache_and_can_target_a_named_snapshot() {
    let project = TestProject::new();
    project.write_text(
        "analysis/wiki/legacy-cache/test-album/test-track.json",
        r#"{"transcript":[]}"#,
    );

    let stdout = project.success(&[
        "migrate",
        "--snapshot",
        "1775667784000-migrated",
    ]);

    assert!(stdout.contains("Migration complete"));
    assert_eq!(
        project.read_json("analysis/wiki/scrapes/1775667784000-migrated/test-album/test-track.json"),
        json!({"transcript": []})
    );
    assert_eq!(
        fs::read_to_string(project.root.join("analysis/wiki/latest-scrape")).unwrap(),
        "1775667784000-migrated"
    );
}

#[test]
fn compare_report_and_merge_work_in_a_temporary_project() {
    let project = TestProject::new();
    let snapshot = "1775667785000-fixture";
    test_cache(&project, snapshot);
    project.write(
        "jekyll/assets/json/test-album/test-track.json",
        &json!([{
            "Index": 1,
            "Start Time": "00:00:00,000",
            "End Time": "00:00:01,000",
            "Speaker": "SPEAKER_00",
            "Text": "Hello"
        }]),
    );

    let compared = project.success(&[
        "compare",
        "--snapshot",
        snapshot,
        "--album",
        "test-album",
        "--track",
        "test-track",
    ]);
    assert!(compared.contains("[compare] test-album/test-track"));

    let report = project.success(&[
        "report",
        "--snapshot",
        snapshot,
        "--album",
        "test-album",
        "--track",
        "test-track",
        "--detail",
    ]);
    assert!(report.contains("Test Album"));
    assert!(report.contains("Alignments"));

    let dry_run = project.success(&[
        "merge",
        "--snapshot",
        snapshot,
        "--album",
        "test-album",
        "--track",
        "test-track",
        "--dry-run",
    ]);
    assert!(
        dry_run.contains("[dry-run]"),
        "unexpected dry-run output:\n{dry_run}"
    );
    assert_eq!(
        project.read_json("jekyll/assets/json/test-album/test-track.json"),
        json!([{
            "Index": 1,
            "Start Time": "00:00:00,000",
            "End Time": "00:00:01,000",
            "Speaker": "SPEAKER_00",
            "Text": "Hello"
        }])
    );

    project.success(&[
        "merge",
        "--snapshot",
        snapshot,
        "--album",
        "test-album",
        "--track",
        "test-track",
    ]);
    let merged = project.read_json("jekyll/assets/json/test-album/test-track.json");
    assert_eq!(merged[0]["Speaker"], "LPC");
    assert_eq!(merged[0]["Text"], "Hello");
}

#[test]
fn merge_refuses_a_stale_source_after_compare() {
    let project = TestProject::new();
    let snapshot = "1775667786000-stale";
    test_cache(&project, snapshot);
    project.write(
        "jekyll/assets/json/test-album/test-track.json",
        &json!([{
            "Index": 1,
            "Speaker": "SPEAKER_00",
            "Text": "Hello"
        }]),
    );
    project.success(&[
        "compare",
        "--snapshot",
        snapshot,
        "--album",
        "test-album",
        "--track",
        "test-track",
    ]);
    project.write(
        "jekyll/assets/json/test-album/test-track.json",
        &json!([{
            "Index": 1,
            "Speaker": "SPEAKER_00",
            "Text": "Changed outside compare"
        }]),
    );

    let stdout = project.success(&[
        "merge",
        "--snapshot",
        snapshot,
        "--album",
        "test-album",
        "--track",
        "test-track",
    ]);
    assert!(stdout.contains("[stale]"));
    assert_eq!(
        project.read_json("jekyll/assets/json/test-album/test-track.json")[0]["Text"],
        "Changed outside compare"
    );
}

#[test]
fn rust_parse_fixture_matches_python_fallback() {
    let project = TestProject::new();
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let fixture = repo_root.join("python/fixtures/wiki/table-transcript.txt");

    let rust_output = project.success(&["parse-fixture", fixture.to_str().unwrap()]);
    let rust_value: Value = serde_json::from_str(&rust_output).unwrap();

    let python_output = Command::new("python3")
        .args([
            "-c",
            r#"
import importlib.util, json, sys
from pathlib import Path
root = Path(sys.argv[1])
spec = importlib.util.spec_from_file_location("wiki", root / "python/wiki_scrape_and_merge.py")
wiki = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(wiki)
text = (root / "python/fixtures/wiki/table-transcript.txt").read_text(encoding="utf-8")
print(json.dumps([[speaker, line] for speaker, line in wiki.parse_transcript_from_wikitext(text)]))
"#,
        ])
        .arg(repo_root)
        .output()
        .unwrap();
    assert!(python_output.status.success());
    let python_value: Value =
        serde_json::from_slice(python_output.stdout.as_slice()).unwrap();

    assert_eq!(rust_value, python_value);
}

#[test]
fn invalid_ratio_arguments_fail_before_external_or_file_work() {
    let project = TestProject::new();
    let output = project.run(&["compare", "--threshold", "1.1"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Ratio must be between"),
        "unexpected compare stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    fs::create_dir_all(
        project
            .root
            .join("analysis/wiki/scrapes")
            .join("1775667787000-validation"),
    )
    .unwrap();
    project.write_text(
        "analysis/wiki/latest-scrape",
        "1775667787000-validation",
    );
    let output = project.run(&["merge", "--auto-threshold=1.1"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Ratio must be between"),
        "unexpected merge stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
