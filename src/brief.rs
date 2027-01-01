use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

use crate::{ai, config};

const MAX_BRIEF_CHARS: usize = 30_000;
const CACHE_VERSION: u32 = 1;

const BRIEF_SYSTEM_PROMPT: &str = r#"You are a careful literary analyst helping an author keep track of a long manuscript.
You will receive one chapter of a book. Read it and return a concise factual brief for that chapter only.

Extract:
- characters: names of people (and named animals or significant entities) that actually appear or are clearly referred to in this chapter, using the name form used in the text. Keep each name short; do not include descriptions.
- time: the probable time period or temporal setting indicated by the chapter (era, year, season, time of day). If the text does not indicate it, say "unspecified". Do not invent details.
- places: names of locations where the chapter's action takes place or that are explicitly mentioned as settings, using the names from the text.

Only use evidence from the supplied chapter. Do not guess from outside knowledge. Do not summarize the plot. Do not translate names. Preserve the original spelling and diacritics of names and places.
Write the time description in the language of the chapter.
If a list is empty, return an empty array. Return JSON only with this exact shape:
{"characters":["..."],"time":"...","places":["..."]}"#;

/// The three facts extracted from one chapter. Stored in the local brief cache
/// and rendered into the whole-book brief.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterBrief {
    #[serde(default)]
    pub characters: Vec<String>,
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub places: Vec<String>,
}

/// Ask the AI to analyze one chapter. `text` is the chapter body; `heading`
/// carries the chapter number/title. Long chapters are truncated rather than
/// split so each chapter produces exactly one request.
pub fn analyze_chapter(
    cfg: &ai::AiConfig,
    book_title: &str,
    chapter_heading: &str,
    text: &str,
) -> Result<ChapterBrief> {
    let prompt = build_brief_prompt(book_title, chapter_heading, text);
    let content = ai::complete(cfg, BRIEF_SYSTEM_PROMPT, &prompt, 1024)?;
    parse_brief(&content)
}

fn build_brief_prompt(book_title: &str, chapter_heading: &str, text: &str) -> String {
    let mut prompt = String::new();
    prompt.push_str("Analyze the chapter below and return the JSON brief.\n");
    if !book_title.trim().is_empty() {
        prompt.push_str("Book: ");
        prompt.push_str(book_title.trim());
        prompt.push('\n');
    }
    if !chapter_heading.trim().is_empty() {
        prompt.push_str("Chapter: ");
        prompt.push_str(chapter_heading.trim());
        prompt.push('\n');
    }
    prompt.push_str("\nChapter text:\n");
    let char_count = text.chars().count();
    if char_count > MAX_BRIEF_CHARS {
        prompt.extend(text.chars().take(MAX_BRIEF_CHARS));
        prompt.push_str("\n[Chapter truncated for length.]");
    } else {
        prompt.push_str(text);
    }
    prompt.push_str("\n\nReturn only the JSON object described in the system prompt.\n");
    prompt
}

fn parse_brief(content: &str) -> Result<ChapterBrief> {
    let json = extract_json(content);
    let value: serde_json::Value = serde_json::from_str(json).with_context(|| {
        let preview: String = content.trim().chars().take(300).collect();
        format!("parse AI brief JSON: {preview}")
    })?;
    let object = value
        .as_object()
        .ok_or_else(|| anyhow!("AI brief is not a JSON object"))?;

    let characters = find_field(
        object,
        &["characters", "character", "names", "characters_present"],
    )
    .map(list_from_value)
    .unwrap_or_default();
    let time = find_field(
        object,
        &[
            "time",
            "time_period",
            "period",
            "era",
            "when",
            "temporal_setting",
        ],
    )
    .map(time_from_value)
    .unwrap_or_default();
    let places = find_field(
        object,
        &[
            "places",
            "place",
            "locations",
            "location",
            "settings",
            "setting",
        ],
    )
    .map(list_from_value)
    .unwrap_or_default();

    Ok(ChapterBrief {
        characters: normalize_list(characters),
        time: time.trim().to_string(),
        places: normalize_list(places),
    })
}

fn extract_json(content: &str) -> &str {
    let start = content.find('{');
    let end = content.rfind('}');
    match (start, end) {
        (Some(start), Some(end)) if end > start => &content[start..=end],
        _ => content,
    }
}

fn find_field<'a>(
    object: &'a serde_json::Map<String, serde_json::Value>,
    names: &[&str],
) -> Option<&'a serde_json::Value> {
    for name in names {
        if let Some(value) = object.get(*name) {
            return Some(value);
        }
    }
    for (key, value) in object {
        let lower = key.to_lowercase();
        if names.iter().any(|name| *name == lower) {
            return Some(value);
        }
    }
    None
}

fn value_to_string(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.trim().to_string()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn list_from_value(value: &serde_json::Value) -> Vec<String> {
    match value {
        serde_json::Value::Array(items) => items.iter().filter_map(value_to_string).collect(),
        serde_json::Value::String(text) => text
            .split(['\n', ',', ';'])
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn time_from_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Array(items) => items
            .iter()
            .filter_map(value_to_string)
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        serde_json::Value::String(text) => text.trim().to_string(),
        serde_json::Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

fn normalize_list(items: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        let item = item.trim().trim_matches('"').trim().to_string();
        if item.is_empty() {
            continue;
        }
        let key = item.to_lowercase();
        if seen.insert(key) {
            out.push(item);
        }
    }
    out
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BriefCacheFile {
    #[serde(default = "default_cache_version")]
    version: u32,
    #[serde(default)]
    chapters: BTreeMap<String, ChapterBrief>,
}

fn default_cache_version() -> u32 {
    CACHE_VERSION
}

impl Default for BriefCacheFile {
    fn default() -> Self {
        Self {
            version: CACHE_VERSION,
            chapters: BTreeMap::new(),
        }
    }
}

fn hash_key(hash: u64) -> String {
    format!("{hash:016x}")
}

/// Load the per-book cache. Missing, corrupt, or older-format files are treated
/// as an empty cache so a bad cache can never block the brief.
fn load_cache(path: &Path) -> BriefCacheFile {
    let Ok(text) = fs::read_to_string(path) else {
        return BriefCacheFile::default();
    };
    match serde_json::from_str::<BriefCacheFile>(&text) {
        Ok(cache) if cache.version == CACHE_VERSION => cache,
        _ => BriefCacheFile::default(),
    }
}

fn save_cache(path: &Path, cache: &BriefCacheFile) -> Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir)?;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    let text = serde_json::to_string_pretty(cache).context("serialize brief cache")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(text.as_bytes())?;
    tmp.as_file().sync_all()?;
    fs::set_permissions(tmp.path(), fs::Permissions::from_mode(0o600))?;
    tmp.persist(path).map_err(|error| anyhow!("{error}"))?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    Ok(())
}

/// Remove the whole per-book brief cache (every chapter's data at once).
pub fn clear_cache(path: &Path) -> Result<bool> {
    let existed = path.exists();
    if existed {
        fs::remove_file(path).with_context(|| format!("remove {}", path.display()))?;
    }
    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir(dir);
    }
    Ok(existed)
}

pub fn cache_path(identity: &str, display: &str) -> Result<PathBuf> {
    let cache = config::cache_dir()?;
    Ok(cache_path_in(&cache, identity, display))
}

pub(crate) fn cache_path_in(cache: &Path, identity: &str, display: &str) -> PathBuf {
    let stem = Path::new(display)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(display);
    let safe = safe_name(stem);
    let hash = fnv1a(identity);
    cache
        .join("briefs")
        .join(format!("{safe}-{hash:08x}"))
        .join("brief.json")
}

fn safe_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(48)
        .collect();
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "book".to_string()
    } else {
        out
    }
}

fn fnv1a(value: &str) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for byte in value.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    hash
}

impl BriefCacheFile {
    pub fn get(&self, hash: u64) -> Option<&ChapterBrief> {
        self.chapters.get(&hash_key(hash))
    }

    pub fn insert(&mut self, hash: u64, brief: ChapterBrief) {
        self.chapters.insert(hash_key(hash), brief);
    }

    pub fn retain_hashes(&mut self, hashes: &[u64]) {
        let keys: BTreeSet<String> = hashes.iter().map(|hash| hash_key(*hash)).collect();
        self.chapters.retain(|key, _| keys.contains(key));
    }
}

/// One chapter snapshot for the worker thread.
#[derive(Clone, Debug)]
pub struct JobChapter {
    pub index: usize,
    pub heading: String,
    pub text: String,
    pub hash: u64,
}

#[derive(Clone, Debug)]
pub struct BriefResult {
    pub brief: ChapterBrief,
    pub cached: bool,
}

/// Analyze every chapter in order, reusing cached chapters and saving each
/// new result. Returns the first cache-save warning, if any.
pub fn run_analysis<F, G>(
    cfg: std::result::Result<ai::AiConfig, String>,
    cache_path: Option<&Path>,
    cache_lock: &Mutex<()>,
    book_title: &str,
    chapters: &[JobChapter],
    cancel: &AtomicBool,
    mut on_started: F,
    mut on_chapter: G,
) -> Option<String>
where
    F: FnMut(usize),
    G: FnMut(usize, std::result::Result<BriefResult, String>),
{
    let mut cache = cache_path.map(load_cache).unwrap_or_default();
    let hashes: Vec<u64> = chapters.iter().map(|chapter| chapter.hash).collect();
    let mut cache_error = None;

    for chapter in chapters {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        on_started(chapter.index);
        if chapter.text.trim().is_empty() {
            on_chapter(
                chapter.index,
                Ok(BriefResult {
                    brief: ChapterBrief::default(),
                    cached: false,
                }),
            );
            continue;
        }
        if let Some(brief) = cache.get(chapter.hash) {
            on_chapter(
                chapter.index,
                Ok(BriefResult {
                    brief: brief.clone(),
                    cached: true,
                }),
            );
            continue;
        }
        let cfg = match &cfg {
            Ok(cfg) => cfg,
            Err(message) => {
                on_chapter(chapter.index, Err(message.clone()));
                continue;
            }
        };
        let result = analyze_chapter(cfg, book_title, &chapter.heading, &chapter.text);
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        match result {
            Ok(brief) => {
                cache.insert(chapter.hash, brief.clone());
                cache.retain_hashes(&hashes);
                if let Some(path) = cache_path {
                    let _guard = cache_lock
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Err(error) = save_cache(path, &cache) {
                        cache_error
                            .get_or_insert_with(|| format!("could not save brief cache: {error}"));
                    }
                }
                on_chapter(
                    chapter.index,
                    Ok(BriefResult {
                        brief,
                        cached: false,
                    }),
                );
            }
            Err(error) => on_chapter(chapter.index, Err(format!("{error}"))),
        }
    }
    cache_error
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BriefLineKind {
    Title,
    Heading,
    Body,
    Muted,
    Good,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BriefLine {
    pub kind: BriefLineKind,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct RenderChapter {
    pub heading: String,
    pub brief: Option<ChapterBrief>,
    pub error: Option<String>,
    pub empty: bool,
}

/// Build the final per-chapter brief. Every chapter gets a heading even when
/// its analysis failed, so the output always covers the whole book.
pub fn render_brief(book_title: &str, chapters: &[RenderChapter]) -> Vec<BriefLine> {
    let mut lines = Vec::new();
    let title = book_title.trim();
    lines.push(BriefLine {
        kind: BriefLineKind::Title,
        text: if title.is_empty() {
            "(Untitled)".to_string()
        } else {
            title.to_string()
        },
    });
    lines.push(BriefLine {
        kind: BriefLineKind::Muted,
        text: "Chapter brief".to_string(),
    });
    lines.push(BriefLine {
        kind: BriefLineKind::Body,
        text: String::new(),
    });

    for (index, chapter) in chapters.iter().enumerate() {
        lines.push(BriefLine {
            kind: BriefLineKind::Heading,
            text: chapter.heading.clone(),
        });
        if chapter.empty {
            lines.push(BriefLine {
                kind: BriefLineKind::Muted,
                text: "  (empty chapter)".to_string(),
            });
        } else if let Some(error) = &chapter.error {
            lines.push(BriefLine {
                kind: BriefLineKind::Error,
                text: format!("  Error: {error}"),
            });
        } else if let Some(brief) = &chapter.brief {
            lines.push(BriefLine {
                kind: BriefLineKind::Body,
                text: format!("  Characters: {}", list_text(&brief.characters)),
            });
            lines.push(BriefLine {
                kind: BriefLineKind::Body,
                text: format!("  Time: {}", time_text(&brief.time)),
            });
            lines.push(BriefLine {
                kind: BriefLineKind::Body,
                text: format!("  Places: {}", list_text(&brief.places)),
            });
        } else {
            lines.push(BriefLine {
                kind: BriefLineKind::Muted,
                text: "  (not analyzed)".to_string(),
            });
        }
        if index + 1 < chapters.len() {
            lines.push(BriefLine {
                kind: BriefLineKind::Body,
                text: String::new(),
            });
        }
    }
    lines
}

fn list_text(items: &[String]) -> String {
    let items: Vec<&str> = items
        .iter()
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .collect();
    if items.is_empty() {
        "—".to_string()
    } else {
        items.join(", ")
    }
}

fn time_text(time: &str) -> &str {
    let time = time.trim();
    if time.is_empty() { "unspecified" } else { time }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_fenced_brief_json() {
        let content = r#"{"characters":["Ayşe","Mehmet"],"time":"19. yüzyıl, kış","places":["İstanbul","Kadıköy"]}"#;
        let brief = parse_brief(content).unwrap();
        assert_eq!(brief.characters, vec!["Ayşe", "Mehmet"]);
        assert_eq!(brief.time, "19. yüzyıl, kış");
        assert_eq!(brief.places, vec!["İstanbul", "Kadıköy"]);

        let fenced = format!("```json\n{content}\n```");
        assert_eq!(parse_brief(&fenced).unwrap(), brief);
    }

    #[test]
    fn parses_aliases_and_string_lists() {
        let content =
            r#"{"names":"Ali, Veli; Ali","time_period":["1900s","winter"],"locations":"Ankara"}"#;
        let brief = parse_brief(content).unwrap();
        assert_eq!(brief.characters, vec!["Ali", "Veli"]);
        assert_eq!(brief.time, "1900s, winter");
        assert_eq!(brief.places, vec!["Ankara"]);
    }

    #[test]
    fn normalizes_empty_brief() {
        let brief = parse_brief(r#"{"characters":[],"time":"","places":null}"#).unwrap();
        assert!(brief.characters.is_empty());
        assert!(brief.time.is_empty());
        assert!(brief.places.is_empty());
    }

    #[test]
    fn brief_prompt_includes_heading_and_truncates() {
        let text = "x".repeat(MAX_BRIEF_CHARS + 50);
        let prompt = build_brief_prompt("My Book", "3. The Garage", &text);
        assert!(prompt.contains("Book: My Book"));
        assert!(prompt.contains("Chapter: 3. The Garage"));
        assert!(prompt.contains("[Chapter truncated for length.]"));
        assert!(prompt.chars().count() < MAX_BRIEF_CHARS + 300);
        assert!(!prompt.contains("The text is English."));
    }

    #[test]
    fn cache_round_trip_and_clear_all_chapters() {
        let tmp = tempfile::tempdir().unwrap();
        let path = cache_path_in(tmp.path(), "local|/tmp/book.odt", "book.odt");
        assert_eq!(
            cache_path_in(tmp.path(), "local|/tmp/book.odt", "book.odt"),
            path
        );
        assert_ne!(
            cache_path_in(tmp.path(), "local|/tmp/other.odt", "book.odt"),
            path
        );

        let mut cache = BriefCacheFile::default();
        cache.insert(
            1,
            ChapterBrief {
                characters: vec!["Alice".to_string()],
                time: "winter".to_string(),
                places: vec!["Paris".to_string()],
            },
        );
        cache.insert(
            2,
            ChapterBrief {
                characters: vec!["Bob".to_string()],
                time: "summer".to_string(),
                places: vec!["Rome".to_string()],
            },
        );
        save_cache(&path, &cache).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let loaded = load_cache(&path);
        assert_eq!(loaded.get(1).unwrap().characters, vec!["Alice"]);
        assert_eq!(loaded.get(2).unwrap().places, vec!["Rome"]);

        assert!(clear_cache(&path).unwrap());
        assert!(!path.exists());
        assert!(!clear_cache(&path).unwrap());
    }

    #[test]
    fn corrupt_cache_is_ignored() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("brief.json");
        fs::write(&path, "not json").unwrap();
        assert!(load_cache(&path).get(1).is_none());
    }

    #[test]
    fn run_analysis_uses_cache_and_skips_empty_chapters() {
        let tmp = tempfile::tempdir().unwrap();
        let path = cache_path_in(tmp.path(), "book", "book.odt");
        let mut cache = BriefCacheFile::default();
        cache.insert(
            7,
            ChapterBrief {
                characters: vec!["Cached".to_string()],
                time: "now".to_string(),
                places: vec!["Here".to_string()],
            },
        );
        save_cache(&path, &cache).unwrap();

        let chapters = vec![
            JobChapter {
                index: 0,
                heading: "1. One".to_string(),
                text: "Some text".to_string(),
                hash: 7,
            },
            JobChapter {
                index: 1,
                heading: "2. Two".to_string(),
                text: "   ".to_string(),
                hash: 8,
            },
        ];
        let cancel = AtomicBool::new(false);
        let cache_lock = Mutex::new(());
        let mut started = Vec::new();
        let mut results = Vec::new();
        let warning = run_analysis(
            Ok(ai::AiConfig::default()),
            Some(&path),
            &cache_lock,
            "Book",
            &chapters,
            &cancel,
            |index| started.push(index),
            |index, result| results.push((index, result)),
        );
        assert!(warning.is_none());
        assert_eq!(started, vec![0, 1]);
        assert_eq!(results.len(), 2);
        assert!(results[0].1.as_ref().unwrap().cached);
        assert_eq!(
            results[0].1.as_ref().unwrap().brief.characters,
            vec!["Cached"]
        );
        assert!(results[1].1.is_ok());
    }

    #[test]
    fn run_analysis_reports_config_error_per_miss() {
        let chapters = vec![JobChapter {
            index: 0,
            heading: "1. One".to_string(),
            text: "Some text".to_string(),
            hash: 9,
        }];
        let cancel = AtomicBool::new(false);
        let cache_lock = Mutex::new(());
        let mut results = Vec::new();
        run_analysis(
            Err("not configured".to_string()),
            None,
            &cache_lock,
            "Book",
            &chapters,
            &cancel,
            |_| {},
            |index, result| results.push((index, result)),
        );
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].1.as_ref().unwrap_err(), "not configured");
    }

    #[test]
    fn render_brief_includes_every_chapter_and_errors() {
        let chapters = vec![
            RenderChapter {
                heading: "1. One".to_string(),
                brief: Some(ChapterBrief {
                    characters: vec!["Alice".to_string(), "Bob".to_string()],
                    time: "winter".to_string(),
                    places: vec![],
                }),
                error: None,
                empty: false,
            },
            RenderChapter {
                heading: "2. Two".to_string(),
                brief: None,
                error: Some("HTTP 500".to_string()),
                empty: false,
            },
            RenderChapter {
                heading: "3. Three".to_string(),
                brief: None,
                error: None,
                empty: true,
            },
        ];
        let lines = render_brief("My Book", &chapters);
        let text: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert!(text.contains(&"My Book"));
        assert!(text.contains(&"1. One"));
        assert!(text.contains(&"  Characters: Alice, Bob"));
        assert!(text.contains(&"  Time: winter"));
        assert!(text.contains(&"  Places: —"));
        assert!(text.contains(&"2. Two"));
        assert!(text.contains(&"  Error: HTTP 500"));
        assert!(text.contains(&"3. Three"));
        assert!(text.contains(&"  (empty chapter)"));
    }
}
