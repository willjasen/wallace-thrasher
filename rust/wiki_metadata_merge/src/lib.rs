use regex::Regex;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

pub const SOURCE_URL: &str = "https://talkinwhipapedia.fandom.com/wiki/Home#Navigation";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetadataRecord {
    pub name: String,
    pub albums: BTreeSet<String>,
    pub kind: Option<String>,
}

pub type TrackAssociations = HashMap<(String, String), BTreeSet<String>>;
pub type AssociationStats = BTreeMap<String, usize>;
pub type AssociationBuild = (TrackAssociations, TrackAssociations, AssociationStats);

impl MetadataRecord {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }
}

pub fn plain_wiki_text(value: &str) -> String {
    static LINKED: OnceLock<Regex> = OnceLock::new();
    static SIMPLE: OnceLock<Regex> = OnceLock::new();
    static TAGS: OnceLock<Regex> = OnceLock::new();
    static WHITESPACE: OnceLock<Regex> = OnceLock::new();
    let mut value = LINKED
        .get_or_init(|| Regex::new(r"\[\[([^\]|]+)\|([^\]]+)\]\]").unwrap())
        .replace_all(value, "$2")
        .to_string();
    value = SIMPLE
        .get_or_init(|| Regex::new(r"\[\[([^\]]+)\]\]").unwrap())
        .replace_all(&value, "$1")
        .to_string();
    value = value.replace("'''", "").replace("''", "");
    value = TAGS
        .get_or_init(|| Regex::new(r"<[^>]+>").unwrap())
        .replace_all(&value, "")
        .to_string();
    WHITESPACE
        .get_or_init(|| Regex::new(r"\s+").unwrap())
        .replace_all(&value, " ")
        .trim()
        .to_string()
}

pub fn normalize_name(value: &str) -> String {
    static WWW: OnceLock<Regex> = OnceLock::new();
    static DOMAINS: OnceLock<Regex> = OnceLock::new();
    static AKA: OnceLock<Regex> = OnceLock::new();
    static NON_ALNUM: OnceLock<Regex> = OnceLock::new();
    static THE: OnceLock<Regex> = OnceLock::new();
    static WHITESPACE: OnceLock<Regex> = OnceLock::new();
    let decomposed: String = plain_wiki_text(value).nfkd().collect();
    let mut value: String = decomposed
        .chars()
        .filter(|character| !unicode_normalization::char::is_combining_mark(*character))
        .collect();
    value = value.to_lowercase().replace('&', " and ");
    value = WWW
        .get_or_init(|| Regex::new(r"\b(?:www\.)?").unwrap())
        .replace_all(&value, "")
        .to_string();
    value = DOMAINS
        .get_or_init(|| Regex::new(r"\.(?:com|org|ca)\b").unwrap())
        .replace_all(&value, "")
        .to_string();
    value = AKA
        .get_or_init(|| Regex::new(r"\ba\.?k\.?a\.?.*$").unwrap())
        .replace_all(&value, "")
        .to_string();
    value = NON_ALNUM
        .get_or_init(|| Regex::new(r"[^a-z0-9]+").unwrap())
        .replace_all(&value, " ")
        .to_string();
    value = THE
        .get_or_init(|| Regex::new(r"\bthe\b").unwrap())
        .replace_all(&value, " ")
        .to_string();
    WHITESPACE
        .get_or_init(|| Regex::new(r"\s+").unwrap())
        .replace_all(&value, " ")
        .trim()
        .to_string()
}

fn section(source: &str, start: &str, end: Option<&str>) -> String {
    let pattern = format!(r"(?im)^==\s*{}\s*==\s*$", regex::escape(start));
    let Some(start_match) = Regex::new(&pattern).unwrap().find(source) else {
        return String::new();
    };
    let tail = &source[start_match.end()..];
    if let Some(end_name) = end {
        let stop_pattern = format!(r"(?im)^==\s*{}\s*==\s*$", regex::escape(end_name));
        if let Some(stop) = Regex::new(&stop_pattern).unwrap().find(tail) {
            return tail[..stop.start()].to_string();
        }
    } else if let Some(stop) = Regex::new(r"(?m)^==[^=].*==\s*$").unwrap().find(tail) {
        return tail[..stop.start()].to_string();
    }
    tail.to_string()
}

fn bold_label(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    if !trimmed.starts_with('*') {
        return None;
    }
    let content = trimmed[1..].trim();
    let start = content.find("'''")?;
    let content = &content[start + 3..];
    let mut end = None;
    let mut search_from = 0;
    while let Some(relative) = content[search_from..].find("'''") {
        let position = search_from + relative;
        let remainder = content[position + 3..].trim_start();
        if remainder.is_empty()
            || remainder.starts_with('-')
            || remainder.starts_with('–')
            || remainder.starts_with('—')
            || remainder.starts_with('(')
        {
            end = Some(position);
            break;
        }
        search_from = position + 3;
    }
    let end = end?;
    let label = plain_wiki_text(&content[..end])
        .trim_matches(|character| matches!(character, ' ' | '-' | '–' | '—'))
        .to_string();
    (!label.is_empty()).then_some(label)
}

fn linked_titles(line: &str) -> Vec<String> {
    Regex::new(r"\[\[([^\]|]+)(\|[^\]]+)?\]\]")
        .unwrap()
        .captures_iter(line)
        .filter_map(|capture| {
            capture
                .get(1)
                .map(|value| value.as_str().trim().to_string())
        })
        .collect()
}

pub fn album_slug_for_wiki_title(title: &str) -> Option<String> {
    let normalized = normalize_name(title);
    let fixed = [
        ("longmont potion castle album", "longmont-potion-castle"),
        ("longmont potion castle", "longmont-potion-castle"),
        ("lpc i", "longmont-potion-castle"),
        ("longmont potion castle ii", "longmont-potion-castle-ii"),
        ("lpc ii", "longmont-potion-castle-ii"),
        ("longmont potion castle iii", "longmont-potion-castle-iii"),
        ("lpc iii", "longmont-potion-castle-iii"),
        ("longmont potion castle vol 4", "longmont-potion-castle-4"),
        ("vol 4", "longmont-potion-castle-4"),
        ("best before 24", "best-before-24"),
        ("tour line live", "tour-line-live"),
        ("alive in 25", "alive-in-25"),
        ("the lpc", "the-longmont-potion-castle"),
        ("the longmont potion castle", "the-longmont-potion-castle"),
        (
            "where in the hell is the lavender house soundtrack",
            "where-in-the-hell-is-the-lavender-house-soundtrack",
        ),
    ];
    for (wiki_title, slug) in fixed {
        if normalized == wiki_title {
            return Some(slug.to_string());
        }
    }
    if let Some(capture) = Regex::new(r"^(?:longmont potion castle|lpc) (\d+)$")
        .unwrap()
        .captures(&normalized)
    {
        let number: u32 = capture[1].parse().ok()?;
        return Some(match number {
            1 => "longmont-potion-castle".to_string(),
            2 => "longmont-potion-castle-ii".to_string(),
            3 => "longmont-potion-castle-iii".to_string(),
            4 => "longmont-potion-castle-4".to_string(),
            other => format!("longmont-potion-castle-{other}"),
        });
    }
    None
}

pub fn parse_aliases(source: &str) -> BTreeMap<String, MetadataRecord> {
    let body = section(source, "Alphabetical aliases", Some("Alias usage by album"));
    let mut records = BTreeMap::new();
    for line in body.lines() {
        let Some(name) = bold_label(line) else {
            continue;
        };
        let key = normalize_name(&name);
        let record = records
            .entry(key.clone())
            .or_insert_with(|| MetadataRecord::new(name));
        for title in linked_titles(line) {
            if let Some(slug) = album_slug_for_wiki_title(&title) {
                record.albums.insert(slug);
            }
        }
    }
    records
}

pub fn parse_organizations(source: &str) -> BTreeMap<String, MetadataRecord> {
    static HEADING: OnceLock<Regex> = OnceLock::new();
    static AKA: OnceLock<Regex> = OnceLock::new();
    let heading_pattern =
        HEADING.get_or_init(|| Regex::new(r"(?i)^===\s*(.*?)\s*===\s*$").unwrap());
    let aka_pattern = AKA.get_or_init(|| Regex::new(r"(?i)\s+a\.?k\.?a\.?.*$").unwrap());
    let body = section(source, "Organizations", Some("Organizations by album"));
    let mut records = BTreeMap::new();
    let mut kind: Option<String> = None;
    for line in body.lines() {
        if let Some(capture) = heading_pattern.captures(line) {
            let label = normalize_name(&capture[1]);
            kind = if label == "real world" {
                Some("real-world".to_string())
            } else if label == "created" {
                Some("created".to_string())
            } else {
                None
            };
            continue;
        }
        let Some(name) = bold_label(line) else {
            continue;
        };
        let mut record = MetadataRecord::new(name);
        record.kind = kind.clone();
        for title in linked_titles(line) {
            if let Some(slug) = album_slug_for_wiki_title(&title) {
                record.albums.insert(slug);
            }
        }
        records.insert(normalize_name(&record.name), record);
    }

    let big_list = section(source, "Just a big list", None);
    let text = big_list
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            (!line.is_empty() && !line.starts_with("[[Category:")).then_some(line)
        })
        .collect::<Vec<_>>()
        .join(" ");
    for item in text.split(',') {
        let name = item.trim().trim_end_matches('.');
        if name.is_empty() {
            continue;
        }
        let key = closest_record_key(name, &records);
        if key.is_some() {
            continue;
        }
        let cleaned = aka_pattern.replace(name, "").trim().to_string();
        let key = normalize_name(&cleaned);
        if !key.is_empty() {
            records.insert(
                key,
                MetadataRecord {
                    name: cleaned,
                    kind: Some("unspecified".to_string()),
                    ..Default::default()
                },
            );
        }
    }
    records
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (row, ac) in a.iter().enumerate() {
        let mut current = vec![row + 1];
        for (column, bc) in b.iter().enumerate() {
            current.push(if ac == bc {
                previous[column]
            } else {
                1 + previous[column]
                    .min(current[column])
                    .min(previous[column + 1])
            });
        }
        previous = current;
    }
    previous[b.len()]
}

pub fn closest_record_key(
    name: &str,
    records: &BTreeMap<String, MetadataRecord>,
) -> Option<String> {
    let key = normalize_name(name);
    if records.contains_key(&key) {
        return Some(key);
    }
    let mut best: Option<(String, f64)> = None;
    for candidate in records.keys() {
        let distance = levenshtein(&key, candidate);
        let ratio = 1.0 - (distance as f64 / key.len().max(candidate.len()).max(1) as f64);
        if ratio >= 0.88 && best.as_ref().is_none_or(|(_, score)| ratio > *score) {
            best = Some((candidate.clone(), ratio));
        }
    }
    best.map(|(key, _)| key)
}

pub fn parse_track_usage(
    source: &str,
    section_name: &str,
    records: &BTreeMap<String, MetadataRecord>,
) -> HashMap<(String, String), BTreeSet<String>> {
    static HEADING: OnceLock<Regex> = OnceLock::new();
    static NUMBERED_TRACK: OnceLock<Regex> = OnceLock::new();
    let heading_pattern =
        HEADING.get_or_init(|| Regex::new(r"(?i)^===\s*(.*?)\s*===\s*$").unwrap());
    let track_pattern =
        NUMBERED_TRACK.get_or_init(|| Regex::new(r#"(?i)^\s*\d+\.\s*"?\[\[([^\]|]+)"#).unwrap());
    let body = section(source, section_name, Some("Just a big list"));
    let mut usage: HashMap<(String, String), BTreeSet<String>> = HashMap::new();
    let mut album_slug: Option<String> = None;
    let mut track_title: Option<String> = None;
    for line in body.lines() {
        if let Some(capture) = heading_pattern.captures(line) {
            album_slug = album_slug_for_wiki_title(&capture[1]);
            track_title = None;
            continue;
        }
        if let Some(capture) = track_pattern.captures(line) {
            track_title = Some(capture[1].trim().to_string());
            continue;
        }
        let Some(name) = bold_label(line) else {
            continue;
        };
        if let (Some(album), Some(track)) = (&album_slug, &track_title) {
            if let Some(key) = closest_record_key(&name, records) {
                usage
                    .entry((album.clone(), track.clone()))
                    .or_default()
                    .insert(key);
            }
        }
    }
    usage
}

fn contains_phrase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    haystack == needle
        || haystack.starts_with(&format!("{needle} "))
        || haystack.ends_with(&format!(" {needle}"))
        || haystack.contains(&format!(" {needle} "))
}

pub fn alias_matches(record: &MetadataRecord, all_text: &str, lpc_text: &str) -> bool {
    let name = normalize_name(&record.name);
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() >= 2 {
        return contains_phrase(all_text, &name);
    }
    if words.is_empty() || name.len() < 3 {
        return false;
    }
    let text = if lpc_text.is_empty() {
        all_text
    } else {
        lpc_text
    };
    let words: Vec<&str> = text.split_whitespace().collect();
    for (index, word) in words.iter().enumerate() {
        if *word != name {
            continue;
        }
        for prefix in [
            "this is",
            "my name is",
            "name is",
            "call me",
            "i am",
            "i m",
            "speaking",
            "it s",
        ] {
            let prefix: Vec<&str> = prefix.split_whitespace().collect();
            for gap in 0..=2 {
                if index >= prefix.len() + gap {
                    let start = index - prefix.len() - gap;
                    if words[start..start + prefix.len()] == prefix {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn organization_matches(record: &MetadataRecord, track_title: &str, all_text: &str) -> bool {
    let name = normalize_name(&record.name);
    let title = normalize_name(track_title);
    if record.kind.as_deref() == Some("unspecified")
        && matches!(name.as_str(), "rope" | "whip" | "good faith")
    {
        return contains_phrase(&title, &name);
    }
    if contains_phrase(all_text, &name) || name == title {
        return true;
    }
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|word| word.len() >= 3)
        .collect();
    if words.len() < 2 {
        return false;
    }
    let combined = format!("{title} {all_text}");
    let present = words
        .iter()
        .filter(|word| contains_phrase(&combined, word))
        .count();
    present == words.len() && words.iter().any(|word| contains_phrase(&title, word))
}

fn as_string_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str())
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_string)
            .collect(),
        Some(Value::String(value)) if !value.trim().is_empty() => vec![value.trim().to_string()],
        _ => Vec::new(),
    }
}

fn append_unique(values: &mut Vec<String>, additions: &[String]) {
    let mut seen: HashSet<String> = values.iter().map(|value| normalize_name(value)).collect();
    let mut additions: Vec<String> = additions.to_vec();
    additions.sort_by_key(|value| value.to_lowercase());
    for addition in additions {
        let key = normalize_name(&addition);
        if !key.is_empty() && seen.insert(key) {
            values.push(addition);
        }
    }
}

pub fn merge_metadata(
    data: &mut Value,
    aliases: &BTreeMap<String, MetadataRecord>,
    organizations: &BTreeMap<String, MetadataRecord>,
    alias_matches: &HashMap<(String, String), BTreeSet<String>>,
    organization_matches: &HashMap<(String, String), BTreeSet<String>>,
) -> (usize, usize, usize) {
    let mut aliases_added = 0;
    let mut establishments_added = 0;
    let mut tracks_changed = 0;
    let Some(albums) = data.get_mut("Albums").and_then(Value::as_array_mut) else {
        return (0, 0, 0);
    };
    for album in albums {
        let Some(album_slug) = album
            .get("Album_Slug")
            .and_then(Value::as_str)
            .map(str::to_string)
        else {
            continue;
        };
        let Some(tracks) = album.get_mut("Tracks").and_then(Value::as_array_mut) else {
            continue;
        };
        for track in tracks {
            let Some(track_slug) = track
                .get("Track_Slug")
                .and_then(Value::as_str)
                .map(str::to_string)
            else {
                continue;
            };
            let track_key = (album_slug.clone(), track_slug);
            let previous_import = track
                .get("Talkin_Whipapedia")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let previous_aliases: HashSet<String> = as_string_list(previous_import.get("Aliases"))
                .iter()
                .map(|value| normalize_name(value))
                .collect();
            let previous_establishments: HashSet<String> =
                as_string_list(previous_import.get("Establishments"))
                    .iter()
                    .map(|value| normalize_name(value))
                    .collect();
            let mut old_aliases: Vec<String> = as_string_list(track.get("Aliases"))
                .into_iter()
                .filter(|value| !previous_aliases.contains(&normalize_name(value)))
                .collect();
            let mut old_establishments: Vec<String> = as_string_list(track.get("Establishments"))
                .into_iter()
                .filter(|value| !previous_establishments.contains(&normalize_name(value)))
                .collect();
            let old_alias_count = old_aliases.len();
            let old_establishment_count = old_establishments.len();
            let mut new_aliases: Vec<String> = alias_matches
                .get(&track_key)
                .into_iter()
                .flatten()
                .filter_map(|key| aliases.get(key).map(|record| record.name.clone()))
                .collect();
            new_aliases.sort_by_key(|value| value.to_lowercase());
            let mut new_establishments: Vec<String> = organization_matches
                .get(&track_key)
                .into_iter()
                .flatten()
                .filter_map(|key| organizations.get(key).map(|record| record.name.clone()))
                .collect();
            new_establishments.sort_by_key(|value| value.to_lowercase());
            let old_alias_keys_before_merge: HashSet<String> = old_aliases
                .iter()
                .map(|value| normalize_name(value))
                .collect();
            let old_establishment_keys_before_merge: HashSet<String> = old_establishments
                .iter()
                .map(|value| normalize_name(value))
                .collect();
            append_unique(&mut old_aliases, &new_aliases);
            append_unique(&mut old_establishments, &new_establishments);
            if old_aliases.is_empty() {
                track.as_object_mut().unwrap().remove("Aliases");
            } else {
                track.as_object_mut().unwrap().insert(
                    "Aliases".to_string(),
                    serde_json::to_value(&old_aliases).unwrap(),
                );
            }
            if old_establishments.is_empty() {
                let object = track.as_object_mut().unwrap();
                object.remove("Establishments");
                object.remove("Establishment_Types");
            } else {
                let object = track.as_object_mut().unwrap();
                object.insert(
                    "Establishments".to_string(),
                    serde_json::to_value(&old_establishments).unwrap(),
                );
                let mut type_map = Map::new();
                for establishment in &old_establishments {
                    let kind = closest_record_key(establishment, organizations)
                        .and_then(|key| {
                            organizations
                                .get(&key)
                                .and_then(|record| record.kind.clone())
                        })
                        .unwrap_or_else(|| "unspecified".to_string());
                    type_map.insert(establishment.clone(), Value::String(kind));
                }
                object.insert("Establishment_Types".to_string(), Value::Object(type_map));
            }
            let imported_aliases: Vec<String> = old_aliases
                .iter()
                .filter(|value| !old_alias_keys_before_merge.contains(&normalize_name(value)))
                .cloned()
                .collect();
            let imported_establishments: Vec<String> = old_establishments
                .iter()
                .filter(|value| {
                    !old_establishment_keys_before_merge.contains(&normalize_name(value))
                })
                .cloned()
                .collect();
            let object = track.as_object_mut().unwrap();
            if imported_aliases.is_empty() && imported_establishments.is_empty() {
                object.remove("Talkin_Whipapedia");
            } else {
                let mut import = Map::new();
                import.insert("Source".to_string(), Value::String(SOURCE_URL.to_string()));
                import.insert(
                    "Aliases".to_string(),
                    Value::Array(
                        imported_aliases
                            .iter()
                            .cloned()
                            .map(Value::String)
                            .collect(),
                    ),
                );
                import.insert(
                    "Establishments".to_string(),
                    Value::Array(
                        imported_establishments
                            .iter()
                            .cloned()
                            .map(Value::String)
                            .collect(),
                    ),
                );
                object.insert("Talkin_Whipapedia".to_string(), Value::Object(import));
            }
            aliases_added += old_aliases.len().saturating_sub(old_alias_count);
            establishments_added += old_establishments
                .len()
                .saturating_sub(old_establishment_count);
            if old_aliases.len() > old_alias_count
                || old_establishments.len() > old_establishment_count
            {
                tracks_changed += 1;
            }
        }
    }
    (aliases_added, establishments_added, tracks_changed)
}

fn track_lookup(
    data: &Value,
) -> (
    BTreeMap<String, Value>,
    HashMap<String, HashMap<String, Value>>,
) {
    let mut albums = BTreeMap::new();
    let mut tracks = HashMap::new();
    if let Some(items) = data.get("Albums").and_then(Value::as_array) {
        for album in items {
            let Some(album_slug) = album.get("Album_Slug").and_then(Value::as_str) else {
                continue;
            };
            albums.insert(album_slug.to_string(), album.clone());
            let mut album_tracks = HashMap::new();
            if let Some(items) = album.get("Tracks").and_then(Value::as_array) {
                for track in items {
                    let key = normalize_name(
                        track
                            .get("Track_Title")
                            .and_then(Value::as_str)
                            .unwrap_or(""),
                    );
                    album_tracks.insert(key, track.clone());
                }
            }
            tracks.insert(album_slug.to_string(), album_tracks);
        }
    }
    (albums, tracks)
}

fn resolve_track(tracks: &HashMap<String, Value>, title: &str) -> Option<Value> {
    let key = normalize_name(title);
    if let Some(track) = tracks.get(&key) {
        return Some(track.clone());
    }
    let mut best: Option<(String, f64)> = None;
    for candidate in tracks.keys() {
        let distance = levenshtein(&key, candidate);
        let ratio = 1.0 - distance as f64 / key.len().max(candidate.len()).max(1) as f64;
        if ratio >= 0.72 && best.as_ref().is_none_or(|(_, score)| ratio > *score) {
            best = Some((candidate.clone(), ratio));
        }
    }
    best.and_then(|(key, _)| tracks.get(&key).cloned())
}

pub fn build_associations(
    data: &Value,
    aliases: &BTreeMap<String, MetadataRecord>,
    organizations: &BTreeMap<String, MetadataRecord>,
    alias_usage: &HashMap<(String, String), BTreeSet<String>>,
    organization_usage: &HashMap<(String, String), BTreeSet<String>>,
    project_root: &std::path::Path,
) -> Result<AssociationBuild, String> {
    let (albums, track_indexes) = track_lookup(data);
    let mut alias_associations: HashMap<(String, String), BTreeSet<String>> = HashMap::new();
    let mut organization_associations: HashMap<(String, String), BTreeSet<String>> = HashMap::new();
    let mut stats = BTreeMap::<String, usize>::new();

    for (usage, destination) in [
        (alias_usage, &mut alias_associations),
        (organization_usage, &mut organization_associations),
    ] {
        for ((album_slug, title), record_keys) in usage {
            if let Some(track) = track_indexes
                .get(album_slug)
                .and_then(|tracks| resolve_track(tracks, title))
                .and_then(|track| {
                    track
                        .get("Track_Slug")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
            {
                destination
                    .entry((album_slug.clone(), track))
                    .or_default()
                    .extend(record_keys.iter().cloned());
                *stats
                    .entry("explicit_associations".to_string())
                    .or_default() += record_keys.len();
            } else {
                *stats
                    .entry("unresolved_explicit_tracks".to_string())
                    .or_default() += 1;
            }
        }
    }

    let mut text_cache: HashMap<(String, String), (String, String)> = HashMap::new();
    for (album_slug, album) in &albums {
        if let Some(tracks) = album.get("Tracks").and_then(Value::as_array) {
            for track in tracks {
                let Some(track_slug) = track.get("Track_Slug").and_then(Value::as_str) else {
                    continue;
                };
                let relative = track
                    .get("Track_JSONPath")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let mut all_lines = Vec::new();
                let mut lpc_lines = Vec::new();
                let relative_path = std::path::Path::new(relative);
                let components: Vec<_> = relative_path.components().collect();
                if components.len() != 1
                    || !matches!(components.first(), Some(std::path::Component::Normal(_)))
                {
                    return Err(format!(
                        "Track JSON path escapes its album directory: {relative:?}"
                    ));
                }
                let path = project_root
                    .join("jekyll/assets/json")
                    .join(album_slug)
                    .join(relative_path);
                if path.exists() {
                    let text = std::fs::read_to_string(&path)
                        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
                    let entries: Vec<Value> = serde_json::from_str(&text).map_err(|error| {
                        format!("invalid track JSON {}: {error}", path.display())
                    })?;
                    for entry in entries {
                        let spoken = entry.get("Text").and_then(Value::as_str).unwrap_or("");
                        let spoken = normalize_name(spoken);
                        if spoken.is_empty() {
                            continue;
                        }
                        all_lines.push(spoken.clone());
                        if entry
                            .get("Speaker")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .eq_ignore_ascii_case("lpc")
                        {
                            lpc_lines.push(spoken);
                        }
                    }
                }
                text_cache.insert(
                    (album_slug.clone(), track_slug.to_string()),
                    (all_lines.join(" "), lpc_lines.join(" ")),
                );
            }
        }
    }

    for (record_key, record) in aliases {
        for album_slug in &record.albums {
            if let Some(album) = albums.get(album_slug) {
                if let Some(tracks) = album.get("Tracks").and_then(Value::as_array) {
                    for track in tracks {
                        if let (Some(track_slug), Some((all_text, lpc_text))) = (
                            track.get("Track_Slug").and_then(Value::as_str),
                            text_cache.get(&(
                                album_slug.clone(),
                                track
                                    .get("Track_Slug")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_string(),
                            )),
                        ) {
                            if alias_matches(record, all_text, lpc_text) {
                                alias_associations
                                    .entry((album_slug.clone(), track_slug.to_string()))
                                    .or_default()
                                    .insert(record_key.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    for (record_key, record) in organizations {
        let candidate_albums: Vec<String> = if record.albums.is_empty() {
            albums.keys().cloned().collect()
        } else {
            record
                .albums
                .iter()
                .filter(|album| albums.contains_key(*album))
                .cloned()
                .collect()
        };
        for album_slug in candidate_albums {
            if let Some(album) = albums.get(&album_slug) {
                if let Some(tracks) = album.get("Tracks").and_then(Value::as_array) {
                    for track in tracks {
                        let track_slug = track
                            .get("Track_Slug")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let title = track
                            .get("Track_Title")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let all_text = text_cache
                            .get(&(album_slug.clone(), track_slug.to_string()))
                            .map(|value| value.0.as_str())
                            .unwrap_or("");
                        if organization_matches(record, title, all_text) {
                            organization_associations
                                .entry((album_slug.clone(), track_slug.to_string()))
                                .or_default()
                                .insert(record_key.clone());
                        }
                    }
                }
            }
        }
    }

    let matched_aliases: BTreeSet<String> =
        alias_associations.values().flatten().cloned().collect();
    let matched_organizations: BTreeSet<String> = organization_associations
        .values()
        .flatten()
        .cloned()
        .collect();
    stats.insert("matched_aliases".to_string(), matched_aliases.len());
    stats.insert(
        "matched_organizations".to_string(),
        matched_organizations.len(),
    );
    stats.insert(
        "alias_track_associations".to_string(),
        alias_associations.values().map(BTreeSet::len).sum(),
    );
    stats.insert(
        "organization_track_associations".to_string(),
        organization_associations.values().map(BTreeSet::len).sum(),
    );
    Ok((alias_associations, organization_associations, stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const ALIASES: &str = r#"
== Alphabetical aliases ==
==== B ====
*'''Bart Hacker''' – ''[[Longmont Potion Castle Vol. 4|Vol. 4]]''
*'''[[Bill Murray]]''' – ''[[LPC 11]]''
== Alias usage by album ==
=== ''LPC 11'' ===
1. "[[Helicopter Cannon]]"
* '''Bill Murray'''
== Just a big list ==
ignored
"#;

    const ORGANIZATIONS: &str = r#"
== Organizations ==
=== Real world ===
* '''AT&T''' - ''[[Tour Line Live]]''
=== Created ===
* '''Best Surfaces''' – ''[[Longmont Potion Castle III|LPC 3]]''
==Organizations by album==
===''LPC 3''===
36. "[[Underbakke & Associates]]"
*'''Best Surfaces'''
==Just a big list==
Best Surfaces, the Bart Hacker Coalition, UPS.
"#;

    #[test]
    fn parses_aliases_and_album_links() {
        let records = parse_aliases(ALIASES);
        assert_eq!(records["bart hacker"].name, "Bart Hacker");
        assert_eq!(
            records["bart hacker"].albums.iter().next().unwrap(),
            "longmont-potion-castle-4"
        );
        assert_eq!(
            records["bill murray"].albums.iter().next().unwrap(),
            "longmont-potion-castle-11"
        );
    }

    #[test]
    fn parses_organization_types_and_unclassified_list() {
        let records = parse_organizations(ORGANIZATIONS);
        assert_eq!(records["at and t"].kind.as_deref(), Some("real-world"));
        assert_eq!(records["best surfaces"].kind.as_deref(), Some("created"));
        assert_eq!(
            records["bart hacker coalition"].kind.as_deref(),
            Some("unspecified")
        );
    }

    #[test]
    fn parses_explicit_track_usage() {
        let records = parse_organizations(ORGANIZATIONS);
        let usage = parse_track_usage(ORGANIZATIONS, "Organizations by album", &records);
        assert_eq!(
            usage
                .get(&(
                    "longmont-potion-castle-iii".to_string(),
                    "Underbakke & Associates".to_string()
                ))
                .unwrap()
                .iter()
                .next()
                .unwrap(),
            "best surfaces"
        );
    }

    #[test]
    fn matching_and_merge_preserve_python_behavior() {
        let record = MetadataRecord {
            name: "the Bart Hacker Coalition".to_string(),
            kind: None,
            ..Default::default()
        };
        assert!(organization_matches(
            &record,
            "Coalition 1",
            "this is bart hacker i want to form a coalition"
        ));

        let mut data = serde_json::json!({
            "Albums": [{
                "Album_Slug": "album",
                "Tracks": [{
                    "Track_Slug": "track",
                    "Aliases": ["Existing"],
                    "Establishments": "Existing Place"
                }]
            }]
        });
        let aliases = BTreeMap::from([("new name".to_string(), MetadataRecord::new("New Name"))]);
        let organizations = BTreeMap::from([(
            "new place".to_string(),
            MetadataRecord {
                name: "New Place".to_string(),
                kind: Some("created".to_string()),
                ..Default::default()
            },
        )]);
        let alias_matches = HashMap::from([(
            ("album".to_string(), "track".to_string()),
            BTreeSet::from(["new name".to_string()]),
        )]);
        let organization_matches = HashMap::from([(
            ("album".to_string(), "track".to_string()),
            BTreeSet::from(["new place".to_string()]),
        )]);
        merge_metadata(
            &mut data,
            &aliases,
            &organizations,
            &alias_matches,
            &organization_matches,
        );
        let track = &data["Albums"][0]["Tracks"][0];
        assert_eq!(
            track["Aliases"],
            serde_json::json!(["Existing", "New Name"])
        );
        assert_eq!(
            track["Establishments"],
            serde_json::json!(["Existing Place", "New Place"])
        );
        assert_eq!(
            track["Talkin_Whipapedia"]["Aliases"],
            serde_json::json!(["New Name"])
        );
        assert_eq!(
            track["Talkin_Whipapedia"]["Establishments"],
            serde_json::json!(["New Place"])
        );

        merge_metadata(
            &mut data,
            &aliases,
            &organizations,
            &HashMap::new(),
            &HashMap::new(),
        );
        let track = &data["Albums"][0]["Tracks"][0];
        assert_eq!(track["Aliases"], serde_json::json!(["Existing"]));
        assert_eq!(
            track["Establishments"],
            serde_json::json!(["Existing Place"])
        );
        assert!(track.get("Talkin_Whipapedia").is_none());
    }

    #[test]
    fn association_matching_reads_album_json_and_uses_lpc_introductions() {
        let root = tempfile::tempdir().unwrap();
        let track_dir = root.path().join("jekyll/assets/json/album");
        fs::create_dir_all(&track_dir).unwrap();
        fs::write(
            track_dir.join("track.json"),
            r#"[{"Speaker":"Caller","Text":"This is Bert"},{"Speaker":"LPC","Text":"How are you?"}]"#,
        )
        .unwrap();
        let data = serde_json::json!({
            "Albums": [{
                "Album_Slug": "album",
                "Tracks": [{
                    "Track_Slug": "sample",
                    "Track_Title": "Sample Call",
                    "Track_JSONPath": "track.json"
                }]
            }]
        });
        let aliases = BTreeMap::from([(
            "bert".to_string(),
            MetadataRecord {
                name: "Bert".to_string(),
                albums: BTreeSet::from(["album".to_string()]),
                kind: None,
            },
        )]);
        let (found, _, _) = build_associations(
            &data,
            &aliases,
            &BTreeMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            root.path(),
        )
        .unwrap();
        assert!(
            found.is_empty(),
            "non-LPC speech must not qualify when LPC speech exists"
        );

        fs::write(
            track_dir.join("track.json"),
            r#"[{"Speaker":"LPC","Text":"Hey, this is Bert"}]"#,
        )
        .unwrap();
        let (found, _, _) = build_associations(
            &data,
            &aliases,
            &BTreeMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            root.path(),
        )
        .unwrap();
        assert_eq!(
            found[&("album".to_string(), "sample".to_string())],
            BTreeSet::from(["bert".to_string()])
        );
    }

    #[test]
    fn fixture_results_match_python_parser() {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root = manifest.join("../..").canonicalize().unwrap();
        let aliases = fs::read_to_string(manifest.join("tests/fixtures/aliases.txt")).unwrap();
        let organizations =
            fs::read_to_string(manifest.join("tests/fixtures/organizations.txt")).unwrap();

        let rust_aliases = parse_aliases(&aliases);
        let rust_organizations = parse_organizations(&organizations);

        let script = r#"
import importlib.util, json, pathlib, sys
root = pathlib.Path(sys.argv[1])
sys.path.insert(0, str(root / "python"))
spec = importlib.util.spec_from_file_location("wiki_metadata_merge", root / "python/wiki_metadata_merge.py")
module = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = module
spec.loader.exec_module(module)
aliases = pathlib.Path(sys.argv[2]).read_text()
organizations = pathlib.Path(sys.argv[3]).read_text()
print(json.dumps({
    "aliases": {key: {"name": record.name, "albums": sorted(record.albums), "kind": record.kind} for key, record in module.parse_aliases(aliases).items()},
    "organizations": {key: {"name": record.name, "albums": sorted(record.albums), "kind": record.kind} for key, record in module.parse_organizations(organizations).items()},
}))
"#;
        let output = std::process::Command::new("python3")
            .arg("-c")
            .arg(script)
            .arg(&root)
            .arg(manifest.join("tests/fixtures/aliases.txt"))
            .arg(manifest.join("tests/fixtures/organizations.txt"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let python: Value = serde_json::from_slice(&output.stdout).unwrap();

        let rust_aliases_json = serde_json::to_value(
            rust_aliases
                .iter()
                .map(|(key, record)| {
                    (
                        key.clone(),
                        serde_json::json!({
                            "name": record.name,
                            "albums": record.albums.iter().collect::<Vec<_>>(),
                            "kind": record.kind,
                        }),
                    )
                })
                .collect::<BTreeMap<_, _>>(),
        )
        .unwrap();
        let rust_organizations_json = serde_json::to_value(
            rust_organizations
                .iter()
                .map(|(key, record)| {
                    (
                        key.clone(),
                        serde_json::json!({
                            "name": record.name,
                            "albums": record.albums.iter().collect::<Vec<_>>(),
                            "kind": record.kind,
                        }),
                    )
                })
                .collect::<BTreeMap<_, _>>(),
        )
        .unwrap();
        assert_eq!(python["aliases"], rust_aliases_json);
        assert_eq!(python["organizations"], rust_organizations_json);
    }

    #[test]
    fn fixture_associations_and_generated_metadata_match_python() {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root = manifest.join("../..").canonicalize().unwrap();
        let aliases_source =
            fs::read_to_string(manifest.join("tests/fixtures/aliases.txt")).unwrap();
        let organizations_source =
            fs::read_to_string(manifest.join("tests/fixtures/organizations.txt")).unwrap();
        let fixture = serde_json::json!({
            "data": {
                "Albums": [
                    {"Album_Slug":"longmont-potion-castle-4","Tracks":[
                        {"Track_Slug":"intro","Track_Title":"Intro","Track_JSONPath":"a.json"}
                    ]},
                    {"Album_Slug":"longmont-potion-castle-11","Tracks":[
                        {"Track_Slug":"helicopter-cannon","Track_Title":"Helicopter Cannon","Track_JSONPath":"b.json"}
                    ]},
                    {"Album_Slug":"tour-line-live","Tracks":[
                        {"Track_Slug":"line-one","Track_Title":"Line One","Track_JSONPath":"c.json"}
                    ]},
                    {"Album_Slug":"longmont-potion-castle-iii","Tracks":[
                        {"Track_Slug":"underbakke-associates","Track_Title":"Underbakke & Associates","Track_JSONPath":"d.json"}
                    ]}
                ]
            },
            "transcripts": {
                "longmont-potion-castle-4":{"a.json":[{"Speaker":"Caller","Text":"The real Bart Hacker called."}]},
                "longmont-potion-castle-11":{"b.json":[{"Speaker":"LPC","Text":"This is Bill Murray."}]},
                "tour-line-live":{"c.json":[{"Speaker":"LPC","Text":"AT&T is on the line."}]},
                "longmont-potion-castle-iii":{"d.json":[]}
            }
        });
        let temp = tempfile::tempdir().unwrap();
        for (album, tracks) in fixture["transcripts"].as_object().unwrap() {
            let directory = temp.path().join("jekyll/assets/json").join(album);
            fs::create_dir_all(&directory).unwrap();
            for (file, entries) in tracks.as_object().unwrap() {
                fs::write(directory.join(file), serde_json::to_vec(entries).unwrap()).unwrap();
            }
        }

        let aliases = parse_aliases(&aliases_source);
        let organizations = parse_organizations(&organizations_source);
        let alias_usage = parse_track_usage(&aliases_source, "Alias usage by album", &aliases);
        let organization_usage = parse_track_usage(
            &organizations_source,
            "Organizations by album",
            &organizations,
        );
        let mut rust_data = fixture["data"].clone();
        let (alias_matches, organization_matches, association_stats) = build_associations(
            &rust_data,
            &aliases,
            &organizations,
            &alias_usage,
            &organization_usage,
            temp.path(),
        )
        .unwrap();
        let merge_stats = merge_metadata(
            &mut rust_data,
            &aliases,
            &organizations,
            &alias_matches,
            &organization_matches,
        );

        let script = r#"
import importlib.util, json, pathlib, sys
root = pathlib.Path(sys.argv[1])
sys.path.insert(0, str(root / "python"))
spec = importlib.util.spec_from_file_location("wiki_metadata_merge", root / "python/wiki_metadata_merge.py")
module = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = module
spec.loader.exec_module(module)
fixture = json.load(sys.stdin)
module.wiki.load_track_json = lambda album, path: fixture["transcripts"].get(album, {}).get(path)
aliases_source = pathlib.Path(sys.argv[2]).read_text()
organizations_source = pathlib.Path(sys.argv[3]).read_text()
aliases = module.parse_aliases(aliases_source)
organizations = module.parse_organizations(organizations_source)
alias_usage = module.parse_track_usage(aliases_source, "Alias usage by album", aliases)
organization_usage = module.parse_track_usage(organizations_source, "Organizations by album", organizations)
alias_matches, organization_matches, association_stats = module.build_associations(
    fixture["data"], aliases, organizations, alias_usage, organization_usage
)
merge_stats = module.merge_metadata(
    fixture["data"], aliases, organizations, alias_matches, organization_matches
)
print(json.dumps({
    "data": fixture["data"],
    "association_stats": association_stats,
    "merge_stats": merge_stats,
}))
"#;
        let mut child = std::process::Command::new("python3")
            .arg("-c")
            .arg(script)
            .arg(&root)
            .arg(manifest.join("tests/fixtures/aliases.txt"))
            .arg(manifest.join("tests/fixtures/organizations.txt"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        serde_json::to_writer(child.stdin.as_mut().unwrap(), &fixture).unwrap();
        drop(child.stdin.take());
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let python: Value = serde_json::from_slice(&output.stdout).unwrap();
        let rust = serde_json::json!({
            "data": rust_data,
            "association_stats": association_stats,
            "merge_stats": {
                "aliases_added": merge_stats.0,
                "establishments_added": merge_stats.1,
                "tracks_changed": merge_stats.2,
            },
        });
        assert_eq!(python, rust);
    }
}
