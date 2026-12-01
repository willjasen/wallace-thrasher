use clap::{Args, Parser, Subcommand};
use regex::Regex;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use wiki_tool::{
    align_wiki_to_json, contains_uncertainty,
    parse_transcript_from_wikitext, prefer_existing_specific_speaker,
    transcript_page_status,
};

const WIKI_API: &str = "https://talkinwhipapedia.fandom.com/api.php";
const USER_AGENT: &str = "wallace-thrasher-wiki-scraper/1.0 (github.com/willjasen/wallace-thrasher)";

#[derive(Parser)]
#[command(name = "wiki-tool", about = "Rust wiki transcript scrape and merge tooling")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Scrape(ScrapeArgs),
    #[command(name = "list-snapshots")]
    ListSnapshots,
    Use(UseArgs),
    Compare(CompareArgs),
    Merge(MergeArgs),
    Report(ReportArgs),
    Migrate(MigrateArgs),
    #[command(hide = true)]
    ParseFixture(ParseFixtureArgs),
}

#[derive(Args)]
struct ScrapeArgs {
    #[arg(long)]
    snapshot: Option<String>,
    #[arg(long)]
    album: Option<String>,
    #[arg(long)]
    track: Option<String>,
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
struct UseArgs {
    snapshot: String,
}

#[derive(Args)]
struct CompareArgs {
    #[arg(long)]
    snapshot: Option<String>,
    #[arg(long)]
    album: Option<String>,
    #[arg(long)]
    track: Option<String>,
    #[arg(long, default_value = "0.4")]
    threshold: f64,
}

#[derive(Args)]
struct MergeArgs {
    #[arg(long)]
    snapshot: Option<String>,
    #[arg(long)]
    album: Option<String>,
    #[arg(long)]
    track: Option<String>,
    #[arg(long)]
    dry_run: bool,
    #[arg(long)]
    speakers_only: bool,
    #[arg(long, default_value = "0.85")]
    auto_threshold: f64,
    #[arg(long, default_value = "0.0")]
    min_coverage: f64,
    #[arg(long)]
    allow_stale: bool,
}

#[derive(Args)]
struct ReportArgs {
    #[arg(long)]
    snapshot: Option<String>,
    #[arg(long)]
    album: Option<String>,
    #[arg(long)]
    track: Option<String>,
    #[arg(long)]
    detail: bool,
}

#[derive(Args)]
struct MigrateArgs {
    #[arg(long)]
    snapshot: Option<String>,
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
struct ParseFixtureArgs {
    path: PathBuf,
}

fn project_root() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if cwd.join("python").join("wiki_scrape_and_merge.py").is_file() {
        return Ok(cwd);
    }
    cwd.parent().map(|p| p.to_path_buf()).ok_or_else(|| "Cannot locate project root".to_string())
}

fn wiki_data_dir(root: &Path) -> PathBuf {
    root.join("analysis").join("wiki")
}

fn snapshots_dir(root: &Path) -> PathBuf {
    wiki_data_dir(root).join("scrapes")
}

fn validate_snapshot(snapshot: &str) -> Result<String, String> {
    let re = Regex::new(r"^\d{13}(?:-[A-Za-z0-9][A-Za-z0-9._-]{0,65})?$").unwrap();
    if !snapshot.starts_with(char::is_numeric) {
        if snapshot.len() < 13 {
            return Err("Snapshot IDs must use a 13-digit Unix timestamp prefix.".to_string());
        }
    }
    if snapshot.len() < 13 || !snapshot.chars().take(13).all(|c| c.is_ascii_digit()) {
        return Err("Snapshot IDs must use a 13-digit Unix timestamp prefix.".to_string());
    }
    if !re.is_match(snapshot) {
        return Err("Invalid snapshot ID.".to_string());
    }
    Ok(snapshot.to_string())
}

fn timestamp_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()
}

fn resolve_snapshot(root: &Path, requested: Option<&str>) -> Option<String> {
    if let Some(snapshot) = requested {
        return validate_snapshot(snapshot).ok();
    }
    fs::read_to_string(wiki_data_dir(root).join("latest-scrape"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| snapshots_dir(root).join(value).is_dir())
}

fn iter_tracks(root: &Path, album_filter: Option<&str>, track_filter: Option<&str>) -> Result<Vec<(Value, Value)>, String> {
    let data_path = root.join("jekyll").join("assets").join("json").join("data.json");
    let data: Value = serde_json::from_slice(&fs::read(data_path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let mut tracks = Vec::new();
    for album in data["Albums"].as_array().unwrap_or(&Vec::new()) {
        let album_slug = album["Album_Slug"].as_str().unwrap_or("");
        if album_filter.is_some_and(|filter| filter != album_slug) {
            continue;
        }
        for track in album["Tracks"].as_array().unwrap_or(&Vec::new()) {
            let track_slug = track["Track_Slug"].as_str().unwrap_or("");
            if track_filter.is_some_and(|filter| filter != track_slug) {
                continue;
            }
            tracks.push((album.clone(), track.clone()));
        }
    }
    Ok(tracks)
}

fn load_cache(root: &Path, snapshot: &str, album: &str, track: &str) -> Option<Value> {
    let path = snapshots_dir(root).join(snapshot).join(album).join(format!("{track}.json"));
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn load_compare(root: &Path, snapshot: &str, album: &str, track: &str) -> Option<Value> {
    let path = wiki_data_dir(root).join("comparisons").join(snapshot).join(album).join(format!("{track}.json"));
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn save_json(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let rendered = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, rendered).map_err(|e| e.to_string())
}

fn file_sha256(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let digest = Sha256::digest(bytes);
    Ok(format!("{digest:x}"))
}

fn ratio_arg(value: f64) -> Result<f64, String> {
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err("Ratio must be between 0 and 1".to_string())
    }
}

fn request_json(client: &reqwest::blocking::Client, url: &str) -> Result<Value, String> {
    let mut last_error = None;
    for attempt in 1..=3 {
        let result = client.get(url).header("User-Agent", USER_AGENT).send();
        match result {
            Ok(response) => match response.json::<Value>() {
                Ok(value) => return Ok(value),
                Err(error) => last_error = Some(error.to_string()),
            },
            Err(error) => last_error = Some(error.to_string()),
        }
        if attempt < 3 {
            thread::sleep(Duration::from_millis(1500 * attempt));
        }
    }
    Err(format!("wiki request failed after 3 attempts: {}", last_error.unwrap_or_default()))
}

fn fetch_wikitext(client: &reqwest::blocking::Client, title: &str) -> Result<Option<Value>, String> {
    let url = urlencoding::encode(title);
    let api_url = format!("{WIKI_API}?action=query&prop=revisions&rvprop=ids%7Ctimestamp%7Ccontent&rvslots=main&titles={url}&format=json&formatversion=2");
    let data = request_json(client, &api_url)?;
    let pages = data.pointer("/query/pages").and_then(Value::as_array).cloned().unwrap_or_default();
    let Some(page) = pages.first() else { return Ok(None); };
    if page["missing"].as_bool().unwrap_or(false) {
        return Ok(None);
    }
    let revisions = page["revisions"].as_array().cloned().unwrap_or_default();
    let Some(revision) = revisions.first() else { return Ok(None); };
    let wikitext = revision.pointer("/slots/main/content").and_then(Value::as_str).unwrap_or("");
    Ok(Some(serde_json::json!({
        "title": page["title"].as_str().unwrap_or(title),
        "pageid": page["pageid"].as_u64(),
        "revision_id": revision["revid"].as_u64(),
        "revision_timestamp": revision["timestamp"].as_str(),
        "wikitext": wikitext,
    })))
}

fn candidate_titles(track_title: &str, album_slug: &str) -> Vec<String> {
    let mut titles = Vec::new();
    let suffixed = if Regex::new(r"^longmont-potion-castle-(\d+)$")
        .unwrap()
        .captures(album_slug)
        .is_some()
    {
        let number = &Regex::new(r"^longmont-potion-castle-(\d+)$").unwrap().captures(album_slug).unwrap()[1];
        Some(format!("{track_title} (LPC {number})"))
    } else if album_slug == "longmont-potion-castle-ii" {
        Some(format!("{track_title} (LPC II)"))
    } else {
        None
    };
    if let Some(title) = suffixed { titles.push(title); }
    titles.push(track_title.to_string());
    titles
}

fn cmd_list_snapshots(root: &Path) -> Result<(), String> {
    let dir = snapshots_dir(root);
    if !dir.is_dir() {
        println!("No snapshots found. Run 'scrape' to create one.");
        return Ok(());
    }
    let latest = resolve_snapshot(root, None);
    let mut snapshots: Vec<String> = fs::read_dir(&dir).map_err(|e| e.to_string())?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .collect();
    snapshots.sort();
    if snapshots.is_empty() {
        println!("No snapshots found. Run 'scrape' to create one.");
        return Ok(());
    }
    let width = snapshots.iter().map(String::len).max().unwrap_or(8);
    println!("  {:<width$}  Status", "Snapshot");
    println!("  {}  {}", "─".repeat(width), "─".repeat(8));
    for snapshot in snapshots {
        let marker = if latest.as_deref() == Some(&snapshot) { "← latest" } else { "" };
        println!("  {snapshot:<width$}  {marker}");
    }
    Ok(())
}

fn cmd_use(root: &Path, snapshot: &str) -> Result<(), String> {
    let snapshot = validate_snapshot(snapshot)?;
    if !snapshots_dir(root).join(&snapshot).is_dir() {
        return Err(format!("Snapshot '{snapshot}' not found under {}.", snapshots_dir(root).display()));
    }
    fs::create_dir_all(wiki_data_dir(root)).map_err(|e| e.to_string())?;
    fs::write(wiki_data_dir(root).join("latest-scrape"), &snapshot).map_err(|e| e.to_string())?;
    println!("Latest → {snapshot}");
    Ok(())
}

fn cmd_migrate(root: &Path, args: MigrateArgs) -> Result<(), String> {
    let legacy = wiki_data_dir(root).join("legacy-cache");
    if !legacy.is_dir() {
        println!("analysis/wiki/legacy-cache/ does not exist. Nothing to migrate.");
        return Ok(());
    }
    let mut albums: Vec<PathBuf> = fs::read_dir(&legacy).map_err(|e| e.to_string())?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path.file_name().and_then(|n| n.to_str()) != Some("snapshots"))
        .collect();
    albums.sort();
    if albums.is_empty() {
        println!("No album directories found under analysis/wiki/legacy-cache/.");
        return Ok(());
    }
    let default_snapshot = timestamp_ms().to_string();
    let snapshot = validate_snapshot(
        args.snapshot.as_deref().unwrap_or(&default_snapshot)
    )?;
    let dest = snapshots_dir(root).join(&snapshot);
    if dest.exists() && !args.force {
        return Err(format!("Snapshot '{snapshot}' already exists. Use --force to merge into it."));
    }
    fs::create_dir_all(snapshots_dir(root)).map_err(|e| e.to_string())?;
    println!("Migrating {} directory(s) → snapshot '{snapshot}'", albums.len());
    for album in albums {
        let name = album.file_name().ok_or("Invalid legacy album name")?;
        println!("  {}/", name.to_string_lossy());
        let target = dest.join(name);
        copy_dir_merge(&album, &target)?;
    }
    let latest_path = wiki_data_dir(root).join("latest-scrape");
    if !latest_path.exists() {
        fs::write(&latest_path, &snapshot).map_err(|e| e.to_string())?;
        println!("Latest → {snapshot}");
    } else {
        println!("Note: latest-scrape was not changed. Run 'use {snapshot}' to switch.");
    }
    println!("\nMigration complete. Original files remain in analysis/wiki/legacy-cache/<album>/.");
    Ok(())
}

fn copy_dir_merge(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir_merge(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn cmd_scrape(root: &Path, args: ScrapeArgs) -> Result<(), String> {
    let default_snapshot = timestamp_ms().to_string();
    let snapshot = validate_snapshot(args.snapshot.as_deref().unwrap_or(&default_snapshot))?;
    let snapshot_dir = snapshots_dir(root).join(&snapshot);
    if snapshot_dir.exists() && !args.force {
        return Err(format!("Snapshot '{snapshot}' already exists. Use --force to overwrite."));
    }
    fs::create_dir_all(&snapshot_dir).map_err(|e| e.to_string())?;
    println!("Snapshot: {snapshot}");

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let tracks = iter_tracks(root, args.album.as_deref(), args.track.as_deref())?;
    let mut fetched = 0usize;
    let mut missing = 0usize;
    let mut skipped = 0usize;

    for (album, track) in tracks {
        let album_slug = album["Album_Slug"].as_str().unwrap_or("");
        let track_slug = track["Track_Slug"].as_str().unwrap_or("");
        let track_title = track["Track_Title"].as_str().unwrap_or(track_slug);
        let cache_path = snapshot_dir.join(album_slug).join(format!("{track_slug}.json"));
        if cache_path.exists() && !args.force {
            println!("  [cache] {album_slug}/{track_slug}");
            skipped += 1;
            continue;
        }

        let mut found = None;
        let mut queried = None;
        for title in candidate_titles(track_title, album_slug) {
            println!("  [fetch] {album_slug}/{track_slug} → '{title}' …");
            thread::sleep(Duration::from_millis(800));
            if let Some(result) = fetch_wikitext(&client, &title)? {
                found = Some(result);
                queried = Some(title);
                break;
            }
        }

        let cache = if let Some(mut result) = found {
            let wikitext = result["wikitext"].as_str().unwrap_or("").to_string();
            let transcript = parse_transcript_from_wikitext(&wikitext);
            let status = transcript_page_status(&wikitext, &transcript);
            let transcript_values: Vec<Value> = transcript
                .into_iter()
                .map(|(speaker, text)| serde_json::json!([speaker, text]))
                .collect();
            let title = result["title"].as_str().unwrap_or(track_title).to_string();
            let wiki_url = format!("https://talkinwhipapedia.fandom.com/wiki/{}", urlencoding::encode(&title).replace("%20", "_"));
            result["queried_as"] = Value::String(queried.unwrap_or_default());
            let mut cache = Map::new();
            cache.insert("album_slug".into(), Value::String(album_slug.to_string()));
            cache.insert("track_slug".into(), Value::String(track_slug.to_string()));
            cache.insert("track_title".into(), Value::String(track_title.to_string()));
            cache.insert("wiki_title".into(), Value::String(title));
            cache.insert("wiki_pageid".into(), result["pageid"].clone());
            cache.insert("wiki_revision_id".into(), result["revision_id"].clone());
            cache.insert("wiki_revision_timestamp".into(), result["revision_timestamp"].clone());
            cache.insert("wiki_url".into(), Value::String(wiki_url));
            cache.insert("transcript".into(), Value::Array(transcript_values));
            for (key, value) in status.as_object().unwrap_or(&Map::new()) {
                cache.insert(key.clone(), value.clone());
            }
            if status["scrape_status"].as_str().unwrap_or("") == "transcript_parsed" {
                fetched += 1;
            } else {
                missing += 1;
            }
            Value::Object(cache)
        } else {
            missing += 1;
            serde_json::json!({
                "album_slug": album_slug,
                "track_slug": track_slug,
                "track_title": track_title,
                "wiki_title": null,
                "wiki_pageid": null,
                "wiki_url": null,
                "transcript": [],
                "not_found": true,
                "scrape_status": "not_found",
                "transcript_incomplete": false,
                "parser": null,
            })
        };
        save_json(&cache_path, &cache)?;
    }
    fs::write(wiki_data_dir(root).join("latest-scrape"), &snapshot).map_err(|e| e.to_string())?;
    println!("\nDone — usable transcripts: {fetched}, cached/skipped: {skipped}, missing or unusable: {missing}");
    println!("Latest snapshot → {snapshot}");
    Ok(())
}

fn cmd_compare(root: &Path, args: CompareArgs) -> Result<(), String> {
    let threshold = ratio_arg(args.threshold)?;
    let snapshot = resolve_snapshot(root, args.snapshot.as_deref()).ok_or_else(|| {
        "No snapshot found. Run 'scrape' first, or pass --snapshot <name>.".to_string()
    })?;
    fs::create_dir_all(wiki_data_dir(root).join("comparisons").join(&snapshot)).map_err(|e| e.to_string())?;
    let tracks = iter_tracks(root, args.album.as_deref(), args.track.as_deref())?;
    let mut processed = 0usize;
    let mut skipped = 0usize;
    let mut no_wiki = 0usize;
    let mut no_json = 0usize;

    for (album, track) in tracks {
        let album_slug = album["Album_Slug"].as_str().unwrap_or("");
        let track_slug = track["Track_Slug"].as_str().unwrap_or("");
        let json_path = track["Track_JSONPath"].as_str().unwrap_or("");
        let cached = match load_cache(root, &snapshot, album_slug, track_slug) {
            Some(cache) => cache,
            None => {
                println!("  [skip]  {album_slug}/{track_slug} — not scraped yet (run 'scrape' first)");
                skipped += 1;
                continue;
            }
        };
        if cached["not_found"].as_bool().unwrap_or(false)
            || cached["transcript"].as_array().map_or(true, |rows| rows.is_empty())
        {
            no_wiki += 1;
            continue;
        }
        let source_path = root.join("jekyll").join("assets").join("json").join(album_slug).join(json_path);
        if !source_path.is_file() {
            println!("  [skip]  {album_slug}/{track_slug} — JSON file not found");
            no_json += 1;
            continue;
        }
        let json_entries: Vec<Value> = serde_json::from_slice(&fs::read(&source_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let wiki_lines: Vec<(Option<String>, String)> = cached["transcript"]
            .as_array()
            .unwrap_or(&Vec::new())
            .iter()
            .filter_map(|row| {
                let row = row.as_array()?;
                let speaker = row.first()?.as_str().map(str::to_string);
                let text = row.get(1)?.as_str()?.to_string();
                Some((speaker, text))
            })
            .collect();
        let mut alignments = align_wiki_to_json(&wiki_lines, &json_entries, threshold)
            .map_err(|e| e.to_string())?;

        let mut speaker_scores: BTreeMap<(String, String), (f64, usize)> = BTreeMap::new();
        for alignment in &alignments {
            let code = alignment["json_speaker"].as_str().unwrap_or("");
            let name = alignment["wiki_speaker"].as_str();
            let similarity = alignment["similarity"].as_f64().unwrap_or(0.0);
            if let (Some(name), true) = (name, Regex::new(r"^SPEAKER_\d+$").unwrap().is_match(code)) {
                if similarity >= 0.60 {
                    let entry = speaker_scores.entry((code.to_string(), name.to_string())).or_insert((0.0, 0));
                    entry.0 += similarity;
                    entry.1 += 1;
                }
            }
        }
        let mut speaker_map = BTreeMap::new();
        let mut codes: BTreeMap<String, Vec<(String, f64, usize)>> = BTreeMap::new();
        for ((code, name), (score, observations)) in &speaker_scores {
            codes.entry(code.clone()).or_default().push((name.clone(), *score, *observations));
        }
        for (code, mut candidates) in codes {
            candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
            if let Some(winner) = candidates.first() {
                let total: f64 = candidates.iter().map(|candidate| candidate.1).sum();
                let confidence = if total == 0.0 { 0.0 } else { winner.1 / total };
                if confidence >= 0.67 && (winner.2 >= 2 || winner.1 >= 0.85) {
                    speaker_map.insert(code, winner.0.clone());
                }
            }
        }

        for alignment in &mut alignments {
            let code = alignment["json_speaker"].as_str().unwrap_or("").to_string();
            let json_text = alignment["json_text"].as_str().unwrap_or("").to_string();
            let wiki_text = alignment["wiki_text"].as_str().map(str::to_string);
            let similarity = alignment["similarity"].as_f64().unwrap_or(0.0);
            let wiki_speaker = alignment["wiki_speaker"].as_str().map(str::to_string);
            let proposed_speaker = if let Some(name) = wiki_speaker.as_deref() {
                if similarity >= 0.65 {
                    prefer_existing_specific_speaker(&code, name)
                } else {
                    speaker_map.get(&code).cloned().unwrap_or_else(|| code.clone())
                }
            } else {
                speaker_map.get(&code).cloned().unwrap_or_else(|| code.clone())
            };
            alignment["proposed_speaker"] = Value::String(proposed_speaker);
            alignment["speaker_action"] = if wiki_speaker.is_some() && similarity >= 0.65 {
                Value::String("matched_line".into())
            } else if speaker_map.contains_key(&code) {
                Value::String("inferred_mapping".into())
            } else {
                Value::String("keep".into())
            };
            let text_action = if let Some(wiki_text) = wiki_text.as_deref() {
                if similarity >= 0.9999 {
                    "keep"
                } else if contains_uncertainty(wiki_text) {
                    "review"
                } else if similarity >= 0.85 {
                    "auto_correct"
                } else if similarity >= threshold {
                    "review"
                } else {
                    "keep_low_confidence"
                }
            } else {
                "no_wiki_match"
            };
            alignment["proposed_text"] = Value::String(
                if matches!(text_action, "auto_correct" | "approved" | "review") {
                    wiki_text.unwrap_or(json_text.clone())
                } else {
                    json_text
                },
            );
            alignment["text_action"] = Value::String(text_action.to_string());
        }

        let total_wiki = wiki_lines.iter().filter(|(_, text)| !text.is_empty()).count();
        let mut matched_wiki_indices = Vec::new();
        for alignment in &alignments {
            if let Some(indices) = alignment["wiki_indices"].as_array() {
                for index in indices {
                    matched_wiki_indices.push(index.as_u64().unwrap_or(0));
                }
            }
        }
        matched_wiki_indices.sort();
        matched_wiki_indices.dedup();
        let summary = serde_json::json!({
            "total_json_entries": json_entries.len(),
            "total_wiki_lines": total_wiki,
            "matched_wiki_lines": matched_wiki_indices.len(),
            "unmatched_wiki_lines": total_wiki.saturating_sub(matched_wiki_indices.len()),
            "matched": alignments.iter().filter(|alignment| alignment["similarity"].as_f64().unwrap_or(0.0) > 0.0).count(),
            "speakers_to_map": speaker_map.len(),
            "text_auto_correct": alignments.iter().filter(|alignment| alignment["text_action"] == "auto_correct").count(),
            "text_review": alignments.iter().filter(|alignment| alignment["text_action"] == "review").count(),
            "text_group_review": 0,
            "unmatched_json": alignments.iter().filter(|alignment| alignment["match_type"] == "unmatched_json").count(),
        });
        let mut speaker_mapping = serde_json::Map::new();
        for (code, name) in &speaker_map {
            speaker_mapping.insert(code.clone(), Value::String(name.clone()));
        }
        let result = serde_json::json!({
            "format_version": 2,
            "generated_at": format!("{}Z", timestamp_ms()),
            "snapshot": snapshot,
            "album": album["Album"].as_str().unwrap_or(""),
            "album_slug": album_slug,
            "track": track["Track_Title"].as_str().unwrap_or(""),
            "track_slug": track_slug,
            "json_path": format!("jekyll/assets/json/{album_slug}/{json_path}"),
            "json_sha256": file_sha256(&source_path)?,
            "wiki_title": cached["wiki_title"].as_str(),
            "wiki_url": cached["wiki_url"].as_str(),
            "speaker_mapping": Value::Object(speaker_mapping),
            "speaker_mapping_evidence": {},
            "alignments": alignments,
            "summary": summary,
        });
        let compare_path = wiki_data_dir(root).join("comparisons").join(&snapshot).join(album_slug).join(format!("{track_slug}.json"));
        save_json(&compare_path, &result)?;
        println!("  [compare] {album_slug}/{track_slug}  speakers={}  auto_correct={}  review={}  unmatched={}",
            summary["speakers_to_map"], summary["text_auto_correct"], summary["text_review"], summary["unmatched_json"]);
        processed += 1;
    }
    println!("\nDone — compared: {processed}, no wiki: {no_wiki}, no json: {no_json}, skipped: {skipped}");
    Ok(())
}

fn cmd_report(root: &Path, args: ReportArgs) -> Result<(), String> {
    let snapshot = resolve_snapshot(root, args.snapshot.as_deref()).ok_or_else(|| {
        "No snapshot found. Run 'scrape' and 'compare' first, or pass --snapshot <name>.".to_string()
    })?;
    let tracks = iter_tracks(root, args.album.as_deref(), args.track.as_deref())?;
    for (album, track) in tracks {
        let album_slug = album["Album_Slug"].as_str().unwrap_or("");
        let track_slug = track["Track_Slug"].as_str().unwrap_or("");
        let Some(compare) = load_compare(root, &snapshot, album_slug, track_slug) else { continue };
        let summary = &compare["summary"];
        println!("\n{}", "═".repeat(70));
        println!("  {}/{}", compare["album"].as_str().unwrap_or(""), compare["track"].as_str().unwrap_or(""));
        println!("  Wiki: {}", compare["wiki_url"].as_str().unwrap_or("N/A"));
        println!("  {}", "─".repeat(66));
        println!("  JSON entries : {}", summary["total_json_entries"].as_u64().unwrap_or(0));
        println!("  Wiki lines   : {}", summary["total_wiki_lines"].as_u64().unwrap_or(0));
        println!("  Wiki matched : {}", summary["matched_wiki_lines"].as_u64().unwrap_or(0));
        println!("  Wiki missing : {}", summary["unmatched_wiki_lines"].as_u64().unwrap_or(0));
        println!("  Matched      : {}", summary["matched"].as_u64().unwrap_or(0));
        println!("  Unmatched    : {}", summary["unmatched_json"].as_u64().unwrap_or(0));
        println!("  Auto-correct : {} text changes", summary["text_auto_correct"].as_u64().unwrap_or(0));
        println!("  For review   : {} text changes", summary["text_review"].as_u64().unwrap_or(0));
        println!("  Group review : {} grouped entries", summary["text_group_review"].as_u64().unwrap_or(0));
        if let Some(mapping) = compare["speaker_mapping"].as_object() {
            if !mapping.is_empty() {
                println!("  Speaker map  :");
                for (code, name) in mapping {
                    println!("    {code}  →  {}", name.as_str().unwrap_or(""));
                }
            }
        }
        if args.detail {
            if let Some(alignments) = compare["alignments"].as_array() {
                println!("\n  Alignments:");
                for alignment in alignments {
                    let index = alignment["json_index"].as_i64().unwrap_or(0);
                    let action = alignment["text_action"].as_str().unwrap_or("");
                    let marker = match action {
                        "auto_correct" => "✏ ",
                        "approved" => "✓ ",
                        "review" => "? ",
                        "group_review" => "⊞ ",
                        _ => "  ",
                    };
                    let from = alignment["json_speaker"].as_str().unwrap_or("");
                    let to = alignment["proposed_speaker"].as_str().unwrap_or(from);
                    let sim = (alignment["similarity"].as_f64().unwrap_or(0.0) * 100.0).round();
                    println!("  {marker}[{index:3}] [{from}→{to}] ({sim:.0}%)");
                }
            }
        }
    }
    Ok(())
}

fn cmd_merge(root: &Path, args: MergeArgs) -> Result<(), String> {
    let snapshot = resolve_snapshot(root, args.snapshot.as_deref()).ok_or_else(|| {
        "No snapshot found. Run 'scrape' and 'compare' first, or pass --snapshot <name>.".to_string()
    })?;
    let ratio = ratio_arg(args.auto_threshold)?;
    let coverage_ratio = ratio_arg(args.min_coverage)?;
    let tracks = iter_tracks(root, args.album.as_deref(), args.track.as_deref())?;
    let mut merged = 0usize;
    let mut skipped = 0usize;
    let mut stale = 0usize;
    let mut no_compare = 0usize;
    let mut low_coverage = 0usize;
    let backup_run = timestamp_ms().to_string();

    for (album, track) in tracks {
        let album_slug = album["Album_Slug"].as_str().unwrap_or("");
        let track_slug = track["Track_Slug"].as_str().unwrap_or("");
        let json_path = track["Track_JSONPath"].as_str().unwrap_or("");
        let Some(compare) = load_compare(root, &snapshot, album_slug, track_slug) else {
            no_compare += 1;
            continue;
        };
        let alignments = compare["alignments"].as_array().cloned().unwrap_or_default();
        if alignments.is_empty() {
            skipped += 1;
            continue;
        }
        let total = compare["summary"]["total_json_entries"].as_u64().unwrap_or(0) as f64;
        let matched = compare["summary"]["matched"].as_u64().unwrap_or(0) as f64;
        let coverage = if total == 0.0 { 0.0 } else { matched / total };
        if coverage < coverage_ratio {
            println!("  [coverage] {album_slug}/{track_slug} — {:.1}% is below {:.1}%", coverage * 100.0, coverage_ratio * 100.0);
            low_coverage += 1;
            continue;
        }
        let source_path = root.join("jekyll").join("assets").join("json").join(album_slug).join(json_path);
        if !source_path.is_file() {
            println!("  [skip] {album_slug}/{track_slug} — JSON file not found");
            skipped += 1;
            continue;
        }
        let expected_hash = compare["json_sha256"].as_str();
        let current_hash = file_sha256(&source_path)?;
        if expected_hash.is_some_and(|hash| hash != current_hash) && !args.allow_stale {
            println!("  [stale] {album_slug}/{track_slug} — source JSON changed; run 'compare' again");
            stale += 1;
            continue;
        }
        let mut entries: Vec<Value> = serde_json::from_slice(&fs::read(&source_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let mut changed_speaker = 0usize;
        let mut changed_text = 0usize;
        for alignment in alignments {
            let index = alignment["json_index"].as_i64();
            let entry = entries.iter_mut().find(|entry| entry["Index"].as_i64() == index);
            let Some(entry) = entry else { continue };
            let old_speaker = entry["Speaker"].as_str().unwrap_or("").to_string();
            let new_speaker = alignment["proposed_speaker"].as_str().unwrap_or(&old_speaker);
            let new_speaker = prefer_existing_specific_speaker(&old_speaker, new_speaker);
            if new_speaker != old_speaker {
                if !args.dry_run {
                    entry["Speaker"] = Value::String(new_speaker);
                }
                changed_speaker += 1;
            }
            if args.speakers_only {
                continue;
            }
            let old_text = entry["Text"].as_str().unwrap_or("").to_string();
            let wiki_text = alignment["wiki_text"].as_str();
            let similarity = alignment["similarity"].as_f64().unwrap_or(0.0);
            let action = alignment["text_action"].as_str().unwrap_or("keep");
            if let Some(wiki_text) = wiki_text {
                if wiki_text != old_text
                    && matches!(action, "auto_correct" | "approved")
                    && similarity >= ratio
                {
                    if !args.dry_run {
                        entry["Text"] = Value::String(wiki_text.to_string());
                    }
                    changed_text += 1;
                }
            }
        }
        if changed_speaker == 0 && changed_text == 0 {
            skipped += 1;
            continue;
        }
        if !args.dry_run {
            let backup = wiki_data_dir(root).join("merge-backups").join(&backup_run).join(album_slug).join(json_path);
            fs::create_dir_all(backup.parent().unwrap()).map_err(|e| e.to_string())?;
            fs::copy(&source_path, backup).map_err(|e| e.to_string())?;
            save_json(&source_path, &Value::Array(entries)).map_err(|e| e.to_string())?;
        }
        let tag = if args.dry_run { "[dry-run]" } else { "[merged]" };
        println!("  {tag} {album_slug}/{track_slug}  speakers={changed_speaker}  text={changed_text}");
        merged += 1;
    }
    println!("\nDone — merged: {merged}, skipped: {skipped}, below coverage: {low_coverage}, stale: {stale}, no compare: {no_compare}");
    if args.dry_run {
        println!("(dry-run mode — no files were modified)");
    } else if merged > 0 {
        println!("Backups → {}", wiki_data_dir(root).join("merge-backups").join(backup_run).display());
    }
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let result = (|| {
        let root = project_root()?;
        match cli.command {
            Commands::Scrape(args) => cmd_scrape(&root, args),
            Commands::ListSnapshots => cmd_list_snapshots(&root),
            Commands::Use(args) => cmd_use(&root, &args.snapshot),
            Commands::Compare(args) => cmd_compare(&root, args),
            Commands::Merge(args) => cmd_merge(&root, args),
            Commands::Report(args) => cmd_report(&root, args),
            Commands::Migrate(args) => cmd_migrate(&root, args),
            Commands::ParseFixture(args) => {
                let wikitext = fs::read_to_string(args.path).map_err(|e| e.to_string())?;
                println!("{}", serde_json::to_string_pretty(&parse_transcript_from_wikitext(&wikitext)).map_err(|e| e.to_string())?);
                Ok(())
            }
        }
    })();
    if let Err(error) = result {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}
