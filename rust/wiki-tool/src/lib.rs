use regex::Regex;
use serde_json::Value;
use std::collections::BTreeSet;

pub type WikiLine = (Option<String>, String);

pub fn clean_wiki_text(raw: &str) -> String {
    let mut text = raw.to_string();
    let replacements = [
        (r"''''(.+?)''''", r"$1"),
        (r"'''(.+?)'''", r"$1"),
        (r"''(.+?)''", r"$1"),
        (r"\[\[([^\]|]+)\|([^\]]+)\]\]", r"$2"),
        (r"\[\[([^\]]+)\]\]", r"$1"),
        (r"\[https?://[^\s\]]+\s+([^\]]+)\]", r"$1"),
        (r"\[https?://[^\]]+\]", ""),
        (r"<[^>]+>", ""),
    ];
    for (pattern, replacement) in replacements {
        if let Ok(re) = Regex::new(pattern) {
            text = re.replace_all(&text, replacement).to_string();
        }
    }
    Regex::new(r"\s+")
        .unwrap()
        .replace_all(&text, " ")
        .trim()
        .to_string()
}

pub fn extract_cell_content(line: &str) -> String {
    let stripped = line.trim_start_matches(&['|', '!', ' ', '\t'][..]).trim();
    if Regex::new(r"(?i)^((style|class|id|rowspan|colspan|align|valign|width)\s*=)")
        .unwrap()
        .is_match(stripped)
    {
        if let Some((_, content)) = stripped.split_once('|') {
            return content.trim().to_string();
        }
    }
    stripped.to_string()
}

pub fn extract_speaker_name(cell: &str) -> Option<String> {
    let content = cell.trim();
    if content.is_empty() {
        return None;
    }
    let content = content.strip_suffix(':').unwrap_or(content).trim();
    if content.is_empty() {
        return None;
    }

    let patterns = [
        r"\[\[[^\]]*\|<span[^>]*>([^<]+)</span>\]\]",
        r"\[\[[^\]|]+\|([^\]<>]+)\]\]",
        r"<span[^>]*>([^<]+)</span>",
    ];
    for pattern in patterns {
        if let Ok(re) = Regex::new(pattern) {
            if let Some(caps) = re.captures(content) {
                let name = caps.get(1).map(|m| m.as_str().trim()).unwrap_or("");
                if !name.is_empty() {
                    return Some(name.to_string());
                }
            }
        }
    }
    let cleaned = clean_wiki_text(content);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn strip_balanced_leading_templates(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        if !text.starts_with("{{") {
            break;
        }
        let mut depth = 0i32;
        let mut end = None;
        let bytes = text.as_bytes();
        let mut index = 0;
        while index + 1 < bytes.len() {
            if bytes[index..index + 2] == *b"{{" {
                depth += 1;
                index += 2;
            } else if bytes[index..index + 2] == *b"}}" {
                depth -= 1;
                index += 2;
                if depth == 0 {
                    end = Some(index);
                    break;
                }
            } else {
                index += 1;
            }
        }
        match end {
            Some(index) => text = &text[index..],
            None => break,
        }
    }
    text
}

fn parse_legacy_transcript(wikitext: &str) -> Vec<WikiLine> {
    let track_info = Regex::new(r"(?i)\{\{\s*Track[_ ]Info\b").unwrap();
    if !track_info.is_match(wikitext) {
        return Vec::new();
    }
    let mut body = strip_balanced_leading_templates(wikitext).to_string();
    body = strip_balanced_leading_templates(&body).to_string();

    let heading_re = Regex::new(r"(?i)^\s*==+\s*Track transcription\s*==+\s*").unwrap();
    if let Some(found) = heading_re.find(&body) {
        body = body[found.end()..].to_string();
        body = strip_balanced_leading_templates(&body).to_string();
    }
    if let Some(found) = Regex::new(r"(?m)^==[^=]").ok().and_then(|re| re.find(&body)) {
        body.truncate(found.start());
    }
    if let Some(found) = Regex::new(r"(?m)^\[\[Category:").ok().and_then(|re| re.find(&body)) {
        body.truncate(found.start());
    }
    if let Ok(re) = Regex::new(r"(?s)<!--.*?-->") {
        body = re.replace_all(&body, "").to_string();
    }

    let mut lines = Vec::new();
    let mut bold_dialogue_found = false;
    for block in body.split("\n\n").map(str::trim).filter(|b| !b.is_empty()) {
        let block = block.trim();
        let block = Regex::new(r"(?m)^(?:--+|\*\s*\*\s*\*)$")
            .ok()
            .and_then(|re| re.replace(block, "").strip_suffix('\n').map(str::to_string))
            .unwrap_or_else(|| block.to_string());
        if block.is_empty() {
            continue;
        }
        let is_lpc = Regex::new(r"(?s)^'''[\s\S]+'''$")
            .unwrap()
            .is_match(&block)
            || Regex::new(r"(?is)^<b\b[^>]*>[\s\S]+</b>$")
                .unwrap()
                .is_match(&block);
        bold_dialogue_found |= is_lpc;
        let mut text = clean_wiki_text(&block);
        text = Regex::new(r"(?i)</?b\b[^>]*>")
            .unwrap()
            .replace_all(&text, "")
            .trim()
            .to_string();
        if Regex::new(r"(?i)^((thumb\|.*)|(Category:.*))$")
            .unwrap()
            .is_match(&text)
        {
            continue;
        }
        if !text.is_empty() {
            lines.push((if is_lpc { Some("LPC".to_string()) } else { None }, text));
        }
    }
    let has_heading = Regex::new(r"(?i)^\s*==+\s*Track transcription\s*==+\s*")
        .unwrap()
        .is_match(wikitext);
    if !has_heading && !bold_dialogue_found && lines.len() < 2 {
        return Vec::new();
    }
    lines
}

pub fn parse_transcript_from_wikitext(wikitext: &str) -> Vec<WikiLine> {
    let transcript_re = Regex::new(r"(?is)==\s*Transcript\s*==(.*?)(?:\n==\s*\w|\z)").unwrap();
    let Some(found) = transcript_re.captures(wikitext) else {
        return parse_legacy_transcript(wikitext);
    };
    let section = found.get(1).map(|m| m.as_str()).unwrap_or("");
    let table_re = Regex::new(r"(?s)\{\|.*?\|\}").unwrap();
    let mut lines = Vec::new();

    for table in table_re.find_iter(section) {
        let table_text = table.as_str();
        let row_re = Regex::new(r"\n\|-+[^\n]*\n?").unwrap();
        for row in row_re.split(table_text) {
            let mut cell_lines = Vec::new();
            for raw in row.lines() {
                let stripped = raw.trim_start();
                if (stripped.starts_with('|') || stripped.starts_with('!'))
                    && !stripped.starts_with("{|")
                    && !stripped.starts_with("|}")
                    && !stripped.starts_with("|-")
                {
                    cell_lines.push(raw);
                }
            }
            let mut cells = Vec::new();
            for line in cell_lines {
                if let Some((left, right)) = line.split_once("||") {
                    cells.push(left);
                    cells.push(right);
                } else {
                    cells.push(line);
                }
            }
            if cells.len() < 2 {
                if let Some(cell) = cells.first() {
                    let text = clean_wiki_text(&extract_cell_content(cell));
                    if !text.is_empty() {
                        lines.push((None, text));
                    }
                }
                continue;
            }
            let speaker = extract_speaker_name(&extract_cell_content(cells[0]));
            let text = clean_wiki_text(&extract_cell_content(cells[1]));
            if !text.is_empty() {
                lines.push((speaker, text));
            }
        }
    }
    lines
}

pub fn transcript_page_status(wikitext: &str, transcript: &[WikiLine]) -> Value {
    let incomplete = Regex::new(r"(?i)\{\{\s*TranscriptIncomplete\b")
        .unwrap()
        .is_match(wikitext);
    let needed = Regex::new(r"(?i)\{\{\s*Transcript(?:Needed|NeededTrack)\b")
        .unwrap()
        .is_match(wikitext);
    let scrape_status = if !transcript.is_empty() {
        if incomplete { "transcript_incomplete" } else { "transcript_parsed" }
    } else if incomplete {
        "transcript_incomplete_empty"
    } else if needed {
        "transcript_needed"
    } else {
        "page_found_no_transcript"
    };
    let parser = if Regex::new(r"(?i)==\s*Transcript\s*==")
        .unwrap()
        .is_match(wikitext) { "table" } else { "legacy_prose" };
    serde_json::json!({
        "scrape_status": scrape_status,
        "transcript_incomplete": incomplete,
        "parser": parser,
    })
}

pub fn normalize(text: &str) -> String {
    let lower = text.to_lowercase();
    let cleaned: String = lower
        .chars()
        .map(|ch| if ch.is_alphanumeric() || ch == '\'' || ch.is_whitespace() { ch } else { ' ' })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn sequence_ratio(left: &str, right: &str) -> f64 {
    if left.is_empty() && right.is_empty() {
        return 1.0;
    }
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    let mut previous = vec![0usize; right_chars.len() + 1];
    for (i, &left_ch) in left_chars.iter().enumerate() {
        let mut diagonal = 0usize;
        for (j, &right_ch) in right_chars.iter().enumerate() {
            let above = previous[j + 1];
            if left_ch == right_ch {
                let value = diagonal + 1;
                previous[j + 1] = value;
            } else {
                previous[j + 1] = previous[j].max(above);
            }
            diagonal = if i == 0 { 0 } else { above };
        }
    }
    let matches = *previous.last().unwrap_or(&0);
    2.0 * matches as f64 / (left_chars.len() + right_chars.len()) as f64
}

pub fn contains_uncertainty(text: &str) -> bool {
    Regex::new(r"(?i)\[(?:unclear|inaudible|unintelligible|\?)[^\]]*\]")
        .unwrap()
        .is_match(text)
}

pub fn prefer_existing_specific_speaker(existing: &str, wiki: &str) -> String {
    if existing.eq_ignore_ascii_case(wiki) {
        return existing.to_string();
    }
    if existing.contains(' ')
        && existing
            .to_lowercase()
            .starts_with(&format!("{} ", wiki.to_lowercase()))
    {
        return existing.to_string();
    }
    wiki.to_string()
}

pub fn align_wiki_to_json(wiki_lines: &[WikiLine], json_entries: &[Value], threshold: f64) -> Result<Vec<Value>, String> {
    let mut wiki_speech: Vec<(usize, Option<String>, String)> = Vec::new();
    for (index, (speaker, text)) in wiki_lines.iter().enumerate() {
        let action_re = Regex::new(r"^[\[\(][^\]\)]+[\]\)]$").unwrap();
        if !text.is_empty() && !action_re.is_match(text.trim()) {
            wiki_speech.push((index, speaker.clone(), text.clone()));
        }
    }

    let mut indices = BTreeSet::new();
    let mut json_speech = Vec::new();
    for (position, entry) in json_entries.iter().enumerate() {
        let text = entry.get("Text").and_then(Value::as_str).unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        let index = entry.get("Index").and_then(Value::as_u64);
        let index = index.ok_or_else(|| format!("Subtitle entry {} has a non-integer Index.", position + 1))? as i64;
        if !indices.insert(index) {
            return Err(format!("Subtitle JSON contains duplicate Index {}.", index));
        }
        json_speech.push((index, entry.clone()));
    }

    let mut alignments = Vec::new();
    let mut wiki_position = 0usize;
    let mut json_position = 0usize;
    while json_position < json_speech.len() {
        let (_, entry) = &json_speech[json_position];
        let index = entry["Index"].as_i64().unwrap_or(entry["Index"].as_u64().unwrap_or(0) as i64);
        let json_text = entry["Text"].as_str().unwrap_or("");
        let speaker = entry["Speaker"].as_str().unwrap_or("");
        let mut wiki_speaker = None;
        let mut wiki_text = None;
        let mut wiki_indices = Vec::new();
        let mut similarity = 0.0f64;

        if wiki_position < wiki_speech.len() {
            let (wiki_index, speaker_name, text) = &wiki_speech[wiki_position];
            similarity = sequence_ratio(&normalize(json_text), &normalize(text));
            wiki_indices.push(*wiki_index);
            wiki_speaker = speaker_name.clone();
            wiki_text = Some(text.clone());
            if similarity >= threshold {
                wiki_position += 1;
            } else {
                let mut best_position = wiki_position;
                let mut best_similarity = similarity;
                for candidate in wiki_position + 1..wiki_speech.len().min(wiki_position + 4) {
                    let candidate_similarity = sequence_ratio(
                        &normalize(json_text),
                        &normalize(&wiki_speech[candidate].2),
                    );
                    if candidate_similarity > best_similarity {
                        best_similarity = candidate_similarity;
                        best_position = candidate;
                    }
                }
                if best_similarity >= threshold {
                    wiki_position = best_position + 1;
                    let (_, candidate_speaker, candidate_text) = &wiki_speech[best_position];
                    similarity = best_similarity;
                    wiki_indices = vec![wiki_speech[best_position].0];
                    wiki_speaker = candidate_speaker.clone();
                    wiki_text = Some(candidate_text.clone());
                } else {
                    similarity = 0.0;
                    wiki_speaker = None;
                    wiki_text = None;
                    wiki_indices.clear();
                }
            }
        }

        alignments.push(serde_json::json!({
            "json_index": index,
            "json_speaker": speaker,
            "json_text": json_text,
            "wiki_speaker": wiki_speaker,
            "wiki_text": wiki_text,
            "similarity": (similarity * 10000.0).round() / 10000.0,
            "match_type": if similarity >= 0.9999 { "exact" } else if similarity > 0.0 { "similar" } else { "unmatched_json" },
            "json_group": null,
            "wiki_indices": wiki_indices,
        }));
        json_position += 1;
    }
    while wiki_position < wiki_speech.len() {
        wiki_position += 1;
    }
    Ok(alignments)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_table_fixture() {
        let source = include_str!("../../../python/fixtures/wiki/table-transcript.txt");
        assert_eq!(
            parse_transcript_from_wikitext(source),
            vec![
                (Some("LPC".into()), "Hello, there.".into()),
                (Some("Pam".into()), "Can I help you?".into()),
            ]
        );
    }

    #[test]
    fn parses_legacy_fixture() {
        let source = include_str!("../../../python/fixtures/wiki/legacy-transcript.txt");
        assert_eq!(
            parse_transcript_from_wikitext(source),
            vec![
                (None, "[ring]".into()),
                (None, "Squaresville.".into()),
                (Some("LPC".into()), "Hi.".into()),
                (None, "Hello?".into()),
                (Some("LPC".into()), "Yes, I was calling about my overalls.".into()),
            ]
        );
    }

    #[test]
    fn rejects_duplicate_indices() {
        let entries = vec![
            serde_json::json!({"Index": 1, "Text": "One", "Speaker": "SPEAKER_00"}),
            serde_json::json!({"Index": 1, "Text": "Two", "Speaker": "SPEAKER_00"}),
        ];
        let error = align_wiki_to_json(&[ (None, "One".into()) ], &entries, 0.4).unwrap_err();
        assert!(error.contains("duplicate Index 1"));
    }
}
