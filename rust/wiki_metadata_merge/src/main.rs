use serde_json::Value;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};
use wiki_metadata_merge::{
    build_associations, merge_metadata, parse_aliases, parse_organizations, parse_track_usage,
};

const WIKI_API: &str = "https://talkinwhipapedia.fandom.com/api.php";
const ALIASES_PAGE: &str = "The Many Names of LPC";
const ORGANIZATIONS_PAGE: &str = "The Many Organizations of LPC";

fn fetch_wikitext(title: &str) -> Result<Option<String>, String> {
    let mut last_error = String::new();
    let mut data = None;
    for attempt in 0..3 {
        let output = process::Command::new("curl")
            .args([
                "--fail",
                "--silent",
                "--show-error",
                "--max-time",
                "20",
                "--get",
            ])
            .arg(WIKI_API)
            .args(["--data-urlencode", "action=query"])
            .args(["--data-urlencode", "prop=revisions"])
            .args(["--data-urlencode", "rvprop=ids|timestamp|content"])
            .args(["--data-urlencode", "rvslots=main"])
            .args(["--data-urlencode", &format!("titles={title}")])
            .args(["--data-urlencode", "format=json"])
            .args(["--data-urlencode", "formatversion=2"])
            .output()
            .map_err(|error| format!("wiki request failed: {error}"))?;
        if !output.status.success() {
            last_error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        } else {
            match serde_json::from_slice::<Value>(&output.stdout) {
                Ok(response) => {
                    data = Some(response);
                    break;
                }
                Err(error) => last_error = error.to_string(),
            }
        }
        if attempt < 2 {
            std::thread::sleep(std::time::Duration::from_millis(
                1500 * (attempt as u64 + 1),
            ));
        }
    }
    let data = data.ok_or_else(|| format!("wiki request failed after 3 attempts: {last_error}"))?;
    let Some(pages) = data.pointer("/query/pages").and_then(Value::as_array) else {
        return Ok(None);
    };
    let Some(page) = pages.first() else {
        return Ok(None);
    };
    if page
        .get("missing")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Ok(None);
    }
    Ok(page
        .pointer("/revisions/0/slots/main/content")
        .and_then(Value::as_str)
        .map(str::to_string))
}

fn project_root() -> PathBuf {
    if let Some(root) = env::var_os("WIKI_METADATA_MERGE_ROOT") {
        return PathBuf::from(root);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn data_path(root: &Path) -> PathBuf {
    root.join("jekyll/assets/json/data.json")
}

fn atomic_write(path: &Path, data: &Value) -> Result<(), String> {
    fs::create_dir_all(path.parent().unwrap_or_else(|| Path::new(".")))
        .map_err(|error| error.to_string())?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = path.with_file_name(format!(
        ".{}.{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("data.json"),
        timestamp
    ));
    let result = (|| {
        let mut file = fs::File::create(&temp).map_err(|error| error.to_string())?;
        serde_json::to_writer_pretty(&mut file, data).map_err(|error| error.to_string())?;
        writeln!(file).map_err(|error| error.to_string())?;
        drop(file);
        fs::rename(&temp, path).map_err(|error| error.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn usage() -> &'static str {
    "Usage: python3 python/wiki_metadata_merge.py (--dry-run|--write)"
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        println!("{}", usage());
        return;
    }
    let dry_run = args.iter().any(|arg| arg == "--dry-run");
    let write = args.iter().any(|arg| arg == "--write");
    if dry_run == write {
        eprintln!("{}", usage());
        process::exit(2);
    }

    let root = project_root();
    if args.len() != 1 || (!dry_run && !write) {
        eprintln!("{}", usage());
        process::exit(2);
    }

    let aliases_page = match fetch_wikitext(ALIASES_PAGE) {
        Ok(Some(page)) => page,
        Ok(None) => {
            eprintln!("required wiki metadata page was not found: {ALIASES_PAGE}");
            process::exit(1);
        }
        Err(error) => {
            eprintln!("{error}");
            process::exit(1);
        }
    };
    let organizations_page = match fetch_wikitext(ORGANIZATIONS_PAGE) {
        Ok(Some(page)) => page,
        Ok(None) => {
            eprintln!("required wiki metadata page was not found: {ORGANIZATIONS_PAGE}");
            process::exit(1);
        }
        Err(error) => {
            eprintln!("{error}");
            process::exit(1);
        }
    };
    let aliases = parse_aliases(&aliases_page);
    let organizations = parse_organizations(&organizations_page);
    let alias_usage = parse_track_usage(&aliases_page, "Alias usage by album", &aliases);
    let organization_usage = parse_track_usage(
        &organizations_page,
        "Organizations by album",
        &organizations,
    );

    let path = data_path(&root);
    let mut data: Value = match fs::read_to_string(&path)
        .map_err(|error| error.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))
    {
        Ok(data) => data,
        Err(error) => {
            eprintln!("{error}");
            process::exit(1);
        }
    };
    if !data.is_object() || !data.get("Albums").is_some_and(Value::is_array) {
        eprintln!("{} must contain an 'Albums' list.", path.display());
        process::exit(1);
    }

    let (alias_matches, organization_matches, association_stats) = match build_associations(
        &data,
        &aliases,
        &organizations,
        &alias_usage,
        &organization_usage,
        &root,
    ) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("{error}");
            process::exit(1);
        }
    };
    let (aliases_added, establishments_added, tracks_changed) = merge_metadata(
        &mut data,
        &aliases,
        &organizations,
        &alias_matches,
        &organization_matches,
    );

    let matched_aliases: std::collections::BTreeSet<String> =
        alias_matches.values().flatten().cloned().collect();
    let matched_organizations: std::collections::BTreeSet<String> =
        organization_matches.values().flatten().cloned().collect();
    let mut report = BTreeMap::new();
    report.insert("wiki_aliases".to_string(), serde_json::json!(aliases.len()));
    report.insert(
        "wiki_organizations".to_string(),
        serde_json::json!(organizations.len()),
    );
    for (key, value) in association_stats {
        report.insert(key, serde_json::json!(value));
    }
    report.insert(
        "aliases_added".to_string(),
        serde_json::json!(aliases_added),
    );
    report.insert(
        "establishments_added".to_string(),
        serde_json::json!(establishments_added),
    );
    report.insert(
        "tracks_changed".to_string(),
        serde_json::json!(tracks_changed),
    );
    report.insert(
        "unmatched_aliases".to_string(),
        serde_json::json!(aliases.len().saturating_sub(matched_aliases.len())),
    );
    report.insert(
        "unmatched_organizations".to_string(),
        serde_json::json!(organizations
            .len()
            .saturating_sub(matched_organizations.len())),
    );
    println!("{}", serde_json::to_string_pretty(&report).unwrap());

    if write {
        if let Err(error) = atomic_write(&path, &data) {
            eprintln!("{error}");
            process::exit(1);
        }
        println!(
            "Updated {}",
            path.strip_prefix(&root).unwrap_or(&path).display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_json_without_leaving_temp_files() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("data.json");
        atomic_write(&target, &serde_json::json!({"version": 1})).unwrap();
        atomic_write(&target, &serde_json::json!({"version": 2})).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&target).unwrap()).unwrap(),
            serde_json::json!({"version": 2})
        );
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
