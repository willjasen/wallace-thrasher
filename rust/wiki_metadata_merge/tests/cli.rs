use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ALIASES: &str = include_str!("fixtures/aliases.txt");
const ORGANIZATIONS: &str = include_str!("fixtures/organizations.txt");

fn fixture_root() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let json_root = root.path().join("jekyll/assets/json");
    let data = json!({
        "Albums": [
            {
                "Album_Slug": "longmont-potion-castle-11",
                "Tracks": [{
                    "Track_Slug": "helicopter-cannon",
                    "Track_Title": "Helicopter Cannon",
                    "Track_JSONPath": "track.json",
                    "Aliases": ["Existing Alias"]
                }]
            },
            {
                "Album_Slug": "longmont-potion-castle-iii",
                "Tracks": [{
                    "Track_Slug": "underbakke-associates",
                    "Track_Title": "Underbakke & Associates",
                    "Track_JSONPath": "track.json"
                }]
            }
        ]
    });
    fs::create_dir_all(&json_root).unwrap();
    fs::write(
        json_root.join("data.json"),
        serde_json::to_vec_pretty(&data).unwrap(),
    )
    .unwrap();
    for (album, transcript) in [
        (
            "longmont-potion-castle-11",
            json!([{"Speaker":"LPC","Text":"This is Bill Murray"}]),
        ),
        (
            "longmont-potion-castle-iii",
            json!([{"Speaker":"LPC","Text":"Underbakke & Associates"}]),
        ),
    ] {
        let album_root = json_root.join(album);
        fs::create_dir_all(&album_root).unwrap();
        fs::write(
            album_root.join("track.json"),
            serde_json::to_vec(&transcript).unwrap(),
        )
        .unwrap();
    }
    root
}

fn install_curl_stub(root: &Path, aliases_response: &Value) -> PathBuf {
    let fixtures = root.join("curl-fixtures");
    let bin = root.join("bin");
    fs::create_dir_all(&fixtures).unwrap();
    fs::create_dir_all(&bin).unwrap();
    for (name, value) in [
        ("aliases.json", aliases_response.clone()),
        (
            "organizations.json",
            json!({"query":{"pages":[{"revisions":[{"slots":{"main":{"content":ORGANIZATIONS}}}]}]}}),
        ),
    ] {
        fs::write(fixtures.join(name), serde_json::to_vec(&value).unwrap()).unwrap();
    }
    let curl = bin.join("curl");
    fs::write(
        &curl,
        r#"#!/bin/sh
case "$*" in
  *"titles=The Many Names of LPC"*) cat "$WIKI_FIXTURE_DIR/aliases.json" ;;
  *"titles=The Many Organizations of LPC"*) cat "$WIKI_FIXTURE_DIR/organizations.json" ;;
  *) exit 2 ;;
esac
"#,
    )
    .unwrap();
    let mut permissions = fs::metadata(&curl).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&curl, permissions).unwrap();
    bin
}

fn wiki_response(content: &str) -> Value {
    json!({"query":{"pages":[{"revisions":[{"slots":{"main":{"content":content}}}]}]}})
}

fn run_rust(root: &Path, bin: &Path, action: &str) -> Output {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    Command::new(env!("CARGO_BIN_EXE_wiki_metadata_merge"))
        .arg(action)
        .env("WIKI_METADATA_MERGE_ROOT", root)
        .env("WIKI_FIXTURE_DIR", root.join("curl-fixtures"))
        .env("PATH", path)
        .output()
        .unwrap()
}

fn catalog(root: &Path) -> PathBuf {
    root.join("jekyll/assets/json/data.json")
}

fn python_fallback(root: &Path, action: &str) -> Output {
    let script = r#"
import importlib.util, pathlib, sys
root = pathlib.Path(sys.argv[1])
repo = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(repo / "python"))
spec = importlib.util.spec_from_file_location("wiki_metadata_merge", repo / "python/wiki_metadata_merge.py")
module = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = module
spec.loader.exec_module(module)
pages = {
    module.ALIASES_PAGE: pathlib.Path(sys.argv[3]).read_text(),
    module.ORGANIZATIONS_PAGE: pathlib.Path(sys.argv[4]).read_text(),
}
module.wiki.PROJECT_ROOT = root
module.wiki.DATA_JSON = root / "jekyll/assets/json/data.json"
module.wiki.JSON_SRC_DIR = root / "jekyll/assets/json"
module.wiki.fetch_wikitext = lambda title: {"wikitext": pages[title]}
sys.exit(module.main([sys.argv[5]]))
"#;
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = manifest.join("../..").canonicalize().unwrap();
    Command::new("python3")
        .args(["-c", script])
        .arg(root)
        .arg(repo)
        .arg(manifest.join("tests/fixtures/aliases.txt"))
        .arg(manifest.join("tests/fixtures/organizations.txt"))
        .arg(action)
        .output()
        .unwrap()
}

fn report(output: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let report = stdout.split("\nUpdated ").next().unwrap();
    serde_json::from_str(report).unwrap()
}

#[test]
fn dry_run_and_write_are_isolated_and_match_python() {
    let rust_root = fixture_root();
    let python_root = fixture_root();
    let rust_bin = install_curl_stub(rust_root.path(), &wiki_response(ALIASES));
    let original = fs::read(catalog(rust_root.path())).unwrap();

    let rust_dry_run = run_rust(rust_root.path(), &rust_bin, "--dry-run");
    assert!(
        rust_dry_run.status.success(),
        "{}",
        String::from_utf8_lossy(&rust_dry_run.stderr)
    );
    assert_eq!(fs::read(catalog(rust_root.path())).unwrap(), original);

    let python_dry_run = python_fallback(python_root.path(), "--dry-run");
    assert!(
        python_dry_run.status.success(),
        "{}",
        String::from_utf8_lossy(&python_dry_run.stderr)
    );
    assert_eq!(report(&rust_dry_run), report(&python_dry_run));

    let rust_write = run_rust(rust_root.path(), &rust_bin, "--write");
    assert!(
        rust_write.status.success(),
        "{}",
        String::from_utf8_lossy(&rust_write.stderr)
    );
    let python_write = python_fallback(python_root.path(), "--write");
    assert!(
        python_write.status.success(),
        "{}",
        String::from_utf8_lossy(&python_write.stderr)
    );
    assert_eq!(report(&rust_write), report(&python_write));
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(catalog(rust_root.path())).unwrap()).unwrap(),
        serde_json::from_slice::<Value>(&fs::read(catalog(python_root.path())).unwrap()).unwrap()
    );

    let result: Value =
        serde_json::from_slice(&fs::read(catalog(rust_root.path())).unwrap()).unwrap();
    let tracks = &result["Albums"];
    assert_eq!(
        tracks[0]["Tracks"][0]["Aliases"],
        json!(["Existing Alias", "Bill Murray"])
    );
    assert_eq!(
        tracks[1]["Tracks"][0]["Establishments"],
        json!(["Best Surfaces"])
    );
}

#[test]
fn malformed_catalog_fails_without_writing() {
    let root = fixture_root();
    let bin = install_curl_stub(root.path(), &wiki_response(ALIASES));
    fs::write(catalog(root.path()), "{ invalid json").unwrap();

    let output = run_rust(root.path(), &bin, "--dry-run");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("key must be a string"));
}

#[test]
fn invalid_transcript_and_missing_wiki_page_report_errors() {
    let root = fixture_root();
    let bin = install_curl_stub(root.path(), &wiki_response(ALIASES));
    fs::write(
        root.path()
            .join("jekyll/assets/json/longmont-potion-castle-11/track.json"),
        "{ invalid transcript",
    )
    .unwrap();

    let output = run_rust(root.path(), &bin, "--dry-run");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid track JSON"));

    let missing_root = fixture_root();
    let missing_bin = install_curl_stub(
        missing_root.path(),
        &json!({"query":{"pages":[{"missing":true}]}}),
    );
    let output = run_rust(missing_root.path(), &missing_bin, "--dry-run");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("required wiki metadata page was not found"));
}
