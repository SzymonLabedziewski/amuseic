// Adapted from YouLyPlus (https://github.com/ibratabian17/YouLyPlus), licensed under Apache-2.0.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use amuseic_lyrics::romanize::apply_offline_romanization;
use amuseic_lyrics::{LyricLine, LyricWord, LyricsTiming, ParsedLyrics};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::external_lyrics::{
    LyricsConfig, TrackLyricsQuery, atomic_write, external_lyrics_cache_dir, fnv1a_hex,
    now_epoch_secs,
};
use crate::lyrics_prompts::{create_romanization_prompt, create_translation_prompt};

const GOOGLE_MAX_RETRIES: u32 = 3;
const GOOGLE_RETRY_DELAY_MS: u64 = 500;
const DEEPL_KEYLESS_MAX_BATCH_CHARS: usize = 1400;

static TRANS_HTTP_CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(45))
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .build()
        .unwrap_or_else(|_| Client::new())
});

static SESSION_TRANS_CACHE: LazyLock<Mutex<HashMap<String, ParsedLyrics>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Serialize, Deserialize)]
struct DiskTranslationCacheEntry {
    cached_at_epoch_secs: u64,
    parsed: ParsedLyrics,
}

fn translation_cache_dir() -> PathBuf {
    external_lyrics_cache_dir().join("translations")
}

pub fn clear_translation_caches() {
    if let Ok(mut map) = SESSION_TRANS_CACHE.lock() {
        map.clear();
    }
    let dir = translation_cache_dir();
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn get_cached_translation(key: &str, ttl_secs: Option<u64>) -> Option<ParsedLyrics> {
    if let Ok(map) = SESSION_TRANS_CACHE.lock()
        && let Some(p) = map.get(key)
    {
        return Some(p.clone());
    }
    let ttl = ttl_secs?;
    let path = translation_cache_dir().join(format!("{}.json", fnv1a_hex(key)));
    let raw = std::fs::read_to_string(&path).ok()?;
    let entry: DiskTranslationCacheEntry = serde_json::from_str(&raw).ok()?;
    if now_epoch_secs().saturating_sub(entry.cached_at_epoch_secs) >= ttl {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    put_session_translation(key.to_owned(), entry.parsed.clone());
    Some(entry.parsed)
}

fn put_session_translation(key: String, parsed: ParsedLyrics) {
    if let Ok(mut map) = SESSION_TRANS_CACHE.lock() {
        if map.len() >= 128
            && let Some(first) = map.keys().next().cloned()
        {
            map.remove(&first);
        }
        map.insert(key, parsed);
    }
}

fn put_cached_translation(key: &str, parsed: &ParsedLyrics, ttl_secs: Option<u64>) {
    put_session_translation(key.to_owned(), parsed.clone());
    if ttl_secs.is_none() {
        return;
    }
    let path = translation_cache_dir().join(format!("{}.json", fnv1a_hex(key)));
    let entry = DiskTranslationCacheEntry {
        cached_at_epoch_secs: now_epoch_secs(),
        parsed: parsed.clone(),
    };
    if let Ok(json) = serde_json::to_string(&entry) {
        let _ = atomic_write(&path, json.as_bytes());
    }
}

fn is_latin_char(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x0041..=0x005A
            | 0x0061..=0x007A
            | 0x00C0..=0x00D6
            | 0x00D8..=0x00F6
            | 0x00F8..=0x024F
            | 0x1E00..=0x1EFF
    )
}

fn is_purely_latin_script(text: &str) -> bool {
    text.chars().all(|c| {
        is_latin_char(c)
            || c.is_ascii_digit()
            || c.is_whitespace()
            || c.is_ascii_punctuation()
            || matches!(
                c as u32,
                0x00A0..=0x00BF | 0x2000..=0x206F | 0x2600..=0x26FF | 0x3000..=0x303F
            )
    })
}

fn contains_script(text: &str, script: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    match script {
        "japanese" => text.chars().any(|c| matches!(c as u32, 0x3040..=0x30FF)),
        "korean" => text
            .chars()
            .any(|c| matches!(c as u32, 0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F)),
        "cyrillic" => text.chars().any(|c| matches!(c as u32, 0x0400..=0x04FF)),
        "devanagari" => text.chars().any(|c| matches!(c as u32, 0x0900..=0x097F)),
        "arabic" => text
            .chars()
            .any(|c| matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF)),
        "hebrew" => text.chars().any(|c| matches!(c as u32, 0x0590..=0x05FF)),
        "greek" => text.chars().any(|c| matches!(c as u32, 0x0370..=0x03FF)),
        "thai" => text.chars().any(|c| matches!(c as u32, 0x0E00..=0x0E7F)),
        "latin" => text.chars().any(is_latin_char),
        _ => false,
    }
}

fn is_in_target_script(text: &str, target_script: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    if target_script.is_empty() || target_script == "latin" {
        is_purely_latin_script(text)
    } else {
        contains_script(text, target_script)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ApiChunk {
    text: String,
    #[serde(rename = "chunkIndex")]
    chunk_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ApiRomLine {
    text: String,
    original_line_index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    chunk: Option<Vec<ApiChunk>>,
}

fn clean_json_output(raw: &str) -> String {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix("```json") {
        s = rest.trim();
    } else if let Some(rest) = s.strip_prefix("```JSON") {
        s = rest.trim();
    } else if let Some(rest) = s.strip_prefix("```") {
        s = rest.trim();
    }
    if let Some(rest) = s.strip_suffix("```") {
        s = rest.trim();
    }
    s.to_owned()
}

fn levenshtein_distance(s1: &str, s2: &str) -> usize {
    let a: Vec<char> = s1.chars().collect();
    let b: Vec<char> = s2.chars().collect();
    let m = a.len();
    let n = b.len();
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];
    for j in 1..=n {
        curr[0] = j;
        for i in 1..=m {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            curr[i] = (curr[i - 1] + 1).min(prev[i] + 1).min(prev[i - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m]
}

fn calculate_match_cost(candidate: &str, guide: &str, is_latin: bool) -> f64 {
    let c_trim = candidate.trim();
    let g_trim = guide.trim();
    if c_trim.is_empty() && !g_trim.is_empty() {
        return 50.0;
    }
    let dist = levenshtein_distance(&c_trim.to_lowercase(), &g_trim.to_lowercase()) as f64;
    if is_latin {
        let len_diff = (candidate.chars().count() as isize - guide.chars().count() as isize)
            .unsigned_abs() as f64;
        return dist * 50.0 + len_diff * 0.5;
    }
    let len_diff =
        (c_trim.chars().count() as isize - g_trim.chars().count() as isize).unsigned_abs() as f64;
    let bonus = if candidate.ends_with(' ') { -0.5 } else { 0.0 };
    dist + len_diff * 0.8 + bonus
}

fn align_romanization_anchors(
    full_text: &str,
    romanized_guides: &[String],
    original_syllables: &[String],
) -> Vec<String> {
    let target_chars: Vec<char> = full_text.chars().collect();
    let n = target_chars.len();
    let m = romanized_guides.len();
    if m == 0 {
        return Vec::new();
    }
    if n == 0 {
        return vec![String::new(); m];
    }

    let mut dp = vec![vec![f64::MAX; n + 1]; m + 1];
    let mut path = vec![vec![-1isize; n + 1]; m + 1];
    dp[0][0] = 0.0;

    for i in 1..=m {
        let guide_rom = &romanized_guides[i - 1];
        let orig_syl = original_syllables
            .get(i - 1)
            .map(String::as_str)
            .unwrap_or("");
        let is_latin = is_purely_latin_script(orig_syl);
        let guide_len = guide_rom.chars().count();
        let min_len = if is_latin {
            guide_len.saturating_sub(1).max(1)
        } else {
            1
        };
        let max_len = if is_latin {
            guide_len + 3
        } else {
            (guide_len * 3 + 3).max(15)
        };

        for j in 1..=n {
            let mut best_local = f64::MAX;
            let mut best_prev = -1isize;
            for len in min_len..=max_len {
                if len > j {
                    break;
                }
                let k = j - len;
                if dp[i - 1][k] == f64::MAX {
                    continue;
                }
                let candidate: String = target_chars[k..j].iter().collect();
                let cost = calculate_match_cost(&candidate, guide_rom, is_latin);
                let total = dp[i - 1][k] + cost;
                if total < best_local {
                    best_local = total;
                    best_prev = k as isize;
                }
            }
            dp[i][j] = best_local;
            path[i][j] = best_prev;
        }
    }

    let mut results = vec![String::new(); m];
    let mut curr_j = n;
    if dp[m][n] == f64::MAX {
        let mut min_end = f64::MAX;
        for k in (0..=n).rev() {
            if dp[m][k] < min_end {
                min_end = dp[m][k];
                curr_j = k;
            }
        }
    }

    for i in (1..=m).rev() {
        let prev_j = path[i][curr_j];
        if prev_j < 0 {
            results[i - 1] = String::new();
        } else {
            let pj = prev_j as usize;
            results[i - 1] = target_chars[pj..curr_j].iter().collect();
            curr_j = pj;
        }
    }

    if curr_j > 0 && !results.is_empty() {
        let prefix: String = target_chars[..curr_j].iter().collect();
        results[0] = format!("{prefix}{}", results[0]);
    }
    let total_chars: usize = results.iter().map(|s| s.chars().count()).sum();
    if total_chars < n && !results.is_empty() {
        let suffix: String = target_chars[total_chars..].iter().collect();
        if let Some(last) = results.last_mut() {
            last.push_str(&suffix);
        }
    }
    results
}

fn normalize_google_lang(lang: &str) -> String {
    let raw = lang.trim();
    if raw.is_empty() {
        return "en".to_owned();
    }
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("zh-hans") || lower == "zh-cn" || lower == "zh_cn" {
        return "zh-CN".to_owned();
    }
    if lower.starts_with("zh-hant") || lower == "zh-tw" || lower == "zh_tw" || lower == "zh-hk" {
        return "zh-TW".to_owned();
    }
    if lower == "nb" || lower.starts_with("nb-") {
        return "no".to_owned();
    }
    if lower == "en-au" || lower == "en-gb" || lower == "en-us" {
        return "en".to_owned();
    }
    raw.to_owned()
}

async fn google_translate_single(text: &str, target_lang: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    let tl = normalize_google_lang(target_lang);
    let resp = TRANS_HTTP_CLIENT
        .get("https://translate.googleapis.com/translate_a/single")
        .query(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", tl.as_str()),
            ("dt", "t"),
            ("q", text),
        ])
        .send()
        .await
        .map_err(|e| format!("Google Translate request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Google Translate error: {}", resp.status()));
    }
    let data: Value = resp
        .json()
        .await
        .map_err(|e| format!("Google Translate parse failed: {e}"))?;
    let joined: String = data
        .get(0)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|seg| seg.get(0).and_then(Value::as_str))
                .collect::<String>()
        })
        .unwrap_or_default();
    if joined.is_empty() {
        Err("Google Translate returned empty text".to_owned())
    } else {
        Ok(joined)
    }
}

async fn google_translate_lines(
    texts: &[String],
    target_lang: &str,
) -> Result<Vec<String>, String> {
    let mut out = vec![String::new(); texts.len()];
    let mut success_count = 0usize;
    let mut non_empty_count = 0usize;
    let mut last_err: Option<String> = None;
    const CONCURRENCY: usize = 8;
    for chunk_start in (0..texts.len()).step_by(CONCURRENCY) {
        let chunk_end = (chunk_start + CONCURRENCY).min(texts.len());
        let mut set = tokio::task::JoinSet::new();
        for idx in chunk_start..chunk_end {
            let line = texts[idx].clone();
            if !line.trim().is_empty() {
                non_empty_count += 1;
            }
            let tl = target_lang.to_owned();
            set.spawn(async move {
                let res = google_translate_single(&line, &tl).await;
                (idx, line, res)
            });
        }
        while let Some(joined) = set.join_next().await {
            if let Ok((idx, orig, res)) = joined {
                match res {
                    Ok(val) => {
                        if !orig.trim().is_empty() {
                            success_count += 1;
                        }
                        out[idx] = val;
                    }
                    Err(e) => {
                        last_err = Some(e);
                        out[idx] = orig;
                    }
                }
            }
        }
    }
    if non_empty_count > 0 && success_count == 0 {
        return Err(last_err.unwrap_or_else(|| "Google Translate failed for all lines".to_owned()));
    }
    Ok(out)
}

fn resolve_deepl_target_language(target_lang: &str) -> String {
    let raw = target_lang.trim();
    if raw.is_empty() {
        return "EN-US".to_owned();
    }
    let upper = raw.to_ascii_uppercase();
    let base = raw
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    if upper == "EN-GB" {
        return "EN-GB".to_owned();
    }
    if upper == "EN-US" || upper == "EN" || base == "en" {
        return "EN-US".to_owned();
    }
    if upper == "PT-BR" {
        return "PT-BR".to_owned();
    }
    if upper == "PT-PT" || upper == "PT" || base == "pt" {
        return "PT-PT".to_owned();
    }
    if matches!(upper.as_str(), "ZH-HANT" | "ZH-TW" | "ZH-HK") {
        return "ZH-HANT".to_owned();
    }
    if matches!(upper.as_str(), "ZH-HANS" | "ZH-CN" | "ZH") || base == "zh" {
        return "ZH-HANS".to_owned();
    }
    if matches!(
        upper.as_str(),
        "ES-419" | "ES-ES" | "FR-CA" | "FR-FR" | "DE-CH" | "DE-DE"
    ) {
        return upper;
    }
    if base == "no" || base == "nb" {
        return "NB".to_owned();
    }
    if base == "ku" {
        return "KMR".to_owned();
    }
    if base == "prs" || upper == "FA-AF" {
        return "PRS".to_owned();
    }

    let base_upper = base.to_ascii_uppercase();
    if base_upper.is_empty() {
        "EN-US".to_owned()
    } else {
        base_upper
    }
}

async fn deepl_translate_lines(
    texts: &[String],
    target_lang: &str,
    api_key: &str,
) -> Result<Vec<String>, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("DeepL API Key is missing.".to_owned());
    }
    let base_url = if key.ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate"
    } else {
        "https://api.deepl.com/v2/translate"
    };
    let resolved = resolve_deepl_target_language(target_lang);
    let body = json!({
        "text": texts,
        "target_lang": resolved,
    });
    let resp = TRANS_HTTP_CLIENT
        .post(base_url)
        .header("Authorization", format!("DeepL-Auth-Key {key}"))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("DeepL request failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_txt = resp.text().await.unwrap_or_default();
        return Err(format!("DeepL API Error: {status} {err_txt}"));
    }
    let data: Value = resp
        .json()
        .await
        .map_err(|e| format!("DeepL JSON parse failed: {e}"))?;
    let arr = data
        .get("translations")
        .and_then(Value::as_array)
        .ok_or_else(|| "DeepL returned invalid response".to_owned())?;
    Ok(arr
        .iter()
        .map(|t| {
            t.get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        })
        .collect())
}

fn resolve_deepl_keyless_target(target_lang: &str) -> String {
    let raw = target_lang.trim();
    if raw.is_empty() {
        return "en-US".to_owned();
    }
    let upper = raw.to_ascii_uppercase();
    let base = raw
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    if upper == "EN-GB" {
        return "en-GB".to_owned();
    }
    if upper == "EN-US" || upper == "EN" || base == "en" {
        return "en-US".to_owned();
    }
    if upper == "PT-BR" {
        return "pt-BR".to_owned();
    }
    if upper == "PT-PT" || upper == "PT" || base == "pt" {
        return "pt-PT".to_owned();
    }
    if matches!(upper.as_str(), "ZH-HANT" | "ZH-TW" | "ZH-HK") {
        return "zh-Hant".to_owned();
    }
    if matches!(upper.as_str(), "ZH-HANS" | "ZH-CN" | "ZH") || base == "zh" {
        return "zh-Hans".to_owned();
    }
    if upper == "ES-419" {
        return "es-419".to_owned();
    }
    if base == "no" {
        return "nb".to_owned();
    }
    if base == "ku" {
        return "kmr".to_owned();
    }
    if base == "prs" || upper == "FA-AF" {
        return "prs".to_owned();
    }
    if base.is_empty() {
        "en-US".to_owned()
    } else {
        base
    }
}

fn generate_instance_uuid() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id() as u128;
    let h1 = fnv1a_hex(&format!("{nanos}-{pid}-a"));
    let h2 = fnv1a_hex(&format!("{nanos}-{pid}-b"));
    let hex = format!("{h1}{h2}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

async fn deepl_keyless_translate_batch(
    batch: &[String],
    target_lang: &str,
    instance_id: &str,
) -> Result<Vec<String>, String> {
    let body = json!({
        "text": batch,
        "target_lang": target_lang,
        "usage_type": "translate",
        "app_information": {
            "app_version": "1.59.0",
            "app_build": "10059000",
            "app_name": "chromeExtension",
            "os": "macOS",
            "os_version": "10.15.7",
            "device": "MacIntel",
            "instance_id": instance_id
        }
    });

    let resp = TRANS_HTTP_CLIENT
        .post("https://oneshot-free.www.deepl.com/v1/translate")
        .header(
            "Origin",
            "chrome-extension://cofdbpoegempjloogbagkncekinflcnj",
        )
        .header("Authorization", "None")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("DeepL Keyless request failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_txt = resp.text().await.unwrap_or_default();
        return Err(format!("DeepL Keyless Error ({status}): {err_txt}"));
    }
    let data: Value = resp
        .json()
        .await
        .map_err(|e| format!("DeepL Keyless parse failed: {e}"))?;
    let arr = data
        .get("translations")
        .and_then(Value::as_array)
        .ok_or_else(|| "DeepL Keyless returned invalid structure".to_owned())?;
    Ok(arr
        .iter()
        .map(|t| {
            t.get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        })
        .collect())
}

async fn deepl_keyless_translate_lines(
    texts: &[String],
    target_lang: &str,
) -> Result<Vec<String>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let resolved = resolve_deepl_keyless_target(target_lang);
    let instance_id = generate_instance_uuid();
    let mut all = Vec::with_capacity(texts.len());
    let mut batch: Vec<String> = Vec::new();
    let mut chars_count = 0usize;

    for line in texts {
        let len = line.chars().count();
        if !batch.is_empty() && chars_count + len > DEEPL_KEYLESS_MAX_BATCH_CHARS {
            let res = deepl_keyless_translate_batch(&batch, &resolved, &instance_id).await?;
            all.extend(res);
            batch.clear();
            chars_count = 0;
        }
        batch.push(line.clone());
        chars_count += len;
    }
    if !batch.is_empty() {
        let res = deepl_keyless_translate_batch(&batch, &resolved, &instance_id).await?;
        all.extend(res);
    }
    Ok(all)
}

async fn gemini_translate_lines(
    texts: &[String],
    target_lang: &str,
    config: &LyricsConfig,
    query: Option<&TrackLyricsQuery>,
) -> Result<Vec<String>, String> {
    let api_key = config.gemini_api_key.trim();
    if api_key.is_empty() {
        return Err("Gemini API Key is missing.".to_owned());
    }
    let model = if config.gemini_model.trim().is_empty() {
        "gemini-2.5-flash"
    } else {
        config.gemini_model.trim()
    };
    let is_gemma = model.to_ascii_lowercase().contains("gemma");
    let mut prompt = create_translation_prompt(config, texts, target_lang, query);

    let generation_config = if !is_gemma {
        json!({
            "temperature": 0.0,
            "response_mime_type": "application/json",
            "responseSchema": {
                "type": "OBJECT",
                "properties": {
                    "translated_lyrics": {
                        "type": "ARRAY",
                        "items": { "type": "STRING" }
                    },
                    "target_language": { "type": "STRING" },
                    "source_language": {
                        "type": "ARRAY",
                        "items": { "type": "STRING" }
                    }
                },
                "required": ["translated_lyrics", "target_language"]
            }
        })
    } else {
        prompt.push_str(&format!(
            "\n\nIMPORTANT OUTPUT FORMAT:\nReturn a valid JSON object:\n{{\n  \"translated_lyrics\": [\"line 1\", ...],\n  \"target_language\": \"{target_lang}\"\n}}\nDo not wrap in Markdown code blocks."
        ));
        json!({ "temperature": 0.0 })
    };

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
    );
    let body = json!({
        "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
        "generation_config": generation_config
    });

    let resp = TRANS_HTTP_CLIENT
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Gemini request failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_txt = resp.text().await.unwrap_or_default();
        return Err(format!("Gemini API error {status}: {err_txt}"));
    }

    let data: Value = resp
        .json()
        .await
        .map_err(|e| format!("Gemini response parse failed: {e}"))?;
    if let Some(reason) = data
        .get("promptFeedback")
        .and_then(|f| f.get("blockReason"))
        .and_then(Value::as_str)
    {
        return Err(format!("Gemini translation blocked: {reason}"));
    }

    let raw_text = data
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(Value::as_array)
        .and_then(|p| p.first())
        .and_then(|p| p.get("text"))
        .and_then(Value::as_str)
        .ok_or_else(|| "Gemini returned empty response".to_owned())?;

    let cleaned = clean_json_output(raw_text);
    let parsed: Value =
        serde_json::from_str(&cleaned).map_err(|e| format!("Gemini JSON parse error: {e}"))?;
    let arr = parsed
        .get("translated_lyrics")
        .and_then(Value::as_array)
        .ok_or_else(|| "Missing translated_lyrics array".to_owned())?;
    if arr.len() != texts.len() {
        return Err(format!(
            "Gemini translation length mismatch: expected {}, got {}",
            texts.len(),
            arr.len()
        ));
    }
    Ok(arr
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_owned())
        .collect())
}

async fn openrouter_translate_lines(
    texts: &[String],
    target_lang: &str,
    config: &LyricsConfig,
    query: Option<&TrackLyricsQuery>,
) -> Result<Vec<String>, String> {
    let api_key = config.open_router_api_key.trim();
    if api_key.is_empty() {
        return Err("OpenRouter API Key is missing.".to_owned());
    }
    let model = if config.open_router_model.trim().is_empty() {
        "google/gemini-2.0-flash-001"
    } else {
        config.open_router_model.trim()
    };

    let mut prompt = create_translation_prompt(config, texts, target_lang, query);
    prompt.push_str(&format!(
        "\n\nIMPORTANT OUTPUT FORMAT:\nReturn a valid JSON object:\n{{\n  \"translated_lyrics\": [\"line 1\", ...],\n  \"target_language\": \"{target_lang}\"\n}}\nDo not wrap in Markdown code blocks."
    ));

    let body = json!({
        "model": model,
        "messages": [
            {
                "role": "system",
                "content": "You are a helpful assistant that translates song lyrics. You must return only valid JSON."
            },
            {
                "role": "user",
                "content": prompt
            }
        ],
        "response_format": { "type": "json_object" }
    });

    let resp = TRANS_HTTP_CLIENT
        .post("https://openrouter.ai/api/v1/chat/completions")
        .header("Authorization", format!("Bearer {api_key}"))
        .header("HTTP-Referer", "https://github.com/ibratabian17/YouLyPlus")
        .header("X-Title", "AMuseic")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("OpenRouter request failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_txt = resp.text().await.unwrap_or_default();
        return Err(format!("OpenRouter API error {status}: {err_txt}"));
    }

    let data: Value = resp
        .json()
        .await
        .map_err(|e| format!("OpenRouter JSON parse failed: {e}"))?;
    let raw_content = data
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .ok_or_else(|| "OpenRouter returned empty response".to_owned())?;

    let cleaned = clean_json_output(raw_content);
    let parsed: Value =
        serde_json::from_str(&cleaned).map_err(|e| format!("OpenRouter JSON error: {e}"))?;
    let arr = parsed
        .get("translated_lyrics")
        .and_then(Value::as_array)
        .ok_or_else(|| "Missing translated_lyrics array".to_owned())?;
    Ok(arr
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_owned())
        .collect())
}

async fn google_fetch_romanization_batch(joined_text: &str) -> Result<Vec<String>, String> {
    let mut attempt = 0u32;
    loop {
        let res = TRANS_HTTP_CLIENT
            .get("https://translate.googleapis.com/translate_a/single")
            .query(&[
                ("client", "gtx"),
                ("sl", "auto"),
                ("tl", "en"),
                ("dt", "rm"),
                ("q", joined_text),
            ])
            .send()
            .await;

        let parsed_res: Result<Vec<String>, String> = match res {
            Ok(resp) if resp.status().as_u16() == 429 => Err("Rate Limit Exceeded".to_owned()),
            Ok(resp) if !resp.status().is_success() => {
                Err(format!("Google romanize status {}", resp.status()))
            }
            Ok(resp) => match resp.json::<Value>().await {
                Ok(data) => {
                    let full_str: String = data
                        .get(0)
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|seg| {
                                    seg.get(3)
                                        .and_then(Value::as_str)
                                        .or_else(|| seg.get(2).and_then(Value::as_str))
                                })
                                .collect::<String>()
                        })
                        .unwrap_or_default();
                    if full_str.trim().is_empty() || !is_purely_latin_script(&full_str) {
                        Err("Google Translate returned no Latin romanization".to_owned())
                    } else {
                        Ok(full_str.split('|').map(|s| s.trim().to_owned()).collect())
                    }
                }
                Err(e) => Err(format!("Google romanize JSON error: {e}")),
            },
            Err(e) => Err(format!("Google romanize request error: {e}")),
        };

        match parsed_res {
            Ok(v) => return Ok(v),
            Err(e) => {
                if attempt < GOOGLE_MAX_RETRIES {
                    let delay = GOOGLE_RETRY_DELAY_MS * (1u64 << attempt);
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    attempt += 1;
                } else {
                    return Err(e);
                }
            }
        }
    }
}

async fn google_romanize_texts(texts: &[String]) -> Result<Vec<String>, String> {
    let mut valid_indices = Vec::new();
    let mut texts_to_fetch = Vec::new();
    for (idx, t) in texts.iter().enumerate() {
        if !t.is_empty() && !is_purely_latin_script(t) {
            valid_indices.push(idx);
            texts_to_fetch.push(t.clone());
        }
    }
    if texts_to_fetch.is_empty() {
        return Ok(texts.to_vec());
    }

    let mut out = texts.to_vec();
    let mut any_ok = false;
    let mut last_err: Option<String> = None;
    const BATCH_SIZE: usize = 50;
    for chunk_start in (0..texts_to_fetch.len()).step_by(BATCH_SIZE) {
        let chunk_end = (chunk_start + BATCH_SIZE).min(texts_to_fetch.len());
        let batch = &texts_to_fetch[chunk_start..chunk_end];
        let joined = batch.join("|");
        match google_fetch_romanization_batch(&joined).await {
            Ok(results) => {
                any_ok = true;
                for (bi, orig) in batch.iter().enumerate() {
                    let target_idx = valid_indices[chunk_start + bi];
                    if let Some(r) = results.get(bi)
                        && !r.is_empty()
                    {
                        out[target_idx] = r.clone();
                        continue;
                    }
                    out[target_idx] = orig.clone();
                }
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }
    if !any_ok {
        return Err(last_err.unwrap_or_else(|| "Google romanization failed".to_owned()));
    }
    Ok(out)
}

fn apply_romanized_results_to_parsed(
    parsed: &mut ParsedLyrics,
    line_rom_texts: &[Option<String>],
    line_rom_chunks: &[Option<Vec<String>>],
) -> bool {
    let mut any_changed = false;

    for (idx, line) in parsed.lines.iter_mut().enumerate() {
        if let Some(Some(chunks)) = line_rom_chunks.get(idx)
            && !chunks.is_empty()
            && chunks.len() == line.words.len()
        {
            let mut new_words = Vec::with_capacity(line.words.len());
            let mut full_joined = String::new();
            for (w, c_text) in line.words.iter().zip(chunks.iter()) {
                let has_ws = c_text.ends_with(char::is_whitespace) || w.has_trailing_whitespace;
                let trimmed = c_text.trim_end().to_owned();
                full_joined.push_str(&trimmed);
                if has_ws {
                    full_joined.push(' ');
                }
                new_words.push(LyricWord {
                    begin_ms: w.begin_ms,
                    end_ms: w.end_ms,
                    part_type: w.part_type.clone(),
                    content: trimmed,
                    has_trailing_whitespace: has_ws,
                });
            }
            let joined_trimmed = full_joined.trim().to_owned();
            if !joined_trimmed.is_empty() && joined_trimmed != line.content.trim() {
                line.transliteration = new_words;
                line.transliteration_text = Some(joined_trimmed);
                any_changed = true;
            }
            continue;
        }
        if let Some(Some(text)) = line_rom_texts.get(idx) {
            let trimmed = text.trim();
            if !trimmed.is_empty() && trimmed != line.content.trim() {
                line.transliteration.clear();
                line.transliteration_text = Some(trimmed.to_owned());
                any_changed = true;
            }
        }
    }

    if any_changed {
        let by_key: HashMap<String, (Vec<LyricWord>, Option<String>)> = parsed
            .lines
            .iter()
            .map(|l| {
                (
                    l.key.clone(),
                    (l.transliteration.clone(), l.transliteration_text.clone()),
                )
            })
            .collect();
        for verse in &mut parsed.verses {
            for vline in &mut verse.lines {
                if let Some((tl, tl_text)) = by_key.get(&vline.key) {
                    vline.transliteration = tl.clone();
                    vline.transliteration_text = tl_text.clone();
                }
            }
        }
        parsed.has_transliterations = true;
        parsed.is_transliteration_automatically_created = Some(true);
    }

    any_changed
}

async fn google_romanize_parsed(
    parsed: &ParsedLyrics,
    target_script: &str,
) -> Result<ParsedLyrics, String> {
    if target_script != "latin" {
        return Err(format!(
            "Google Translate only supports Latin transliteration, not \"{target_script}\"."
        ));
    }

    let mut out = parsed.clone();
    let has_word_sync =
        out.timing == LyricsTiming::Word || out.lines.iter().any(|l| !l.words.is_empty());

    if has_word_sync {
        let mut all_lines = Vec::with_capacity(out.lines.len());
        let mut all_syllables = Vec::new();
        let mut line_counts = Vec::with_capacity(out.lines.len());

        for line in &out.lines {
            all_lines.push(line.content.clone());
            line_counts.push(line.words.len());
            for w in &line.words {
                let mut s = w.content.clone();
                if w.has_trailing_whitespace {
                    s.push(' ');
                }
                all_syllables.push(s);
            }
        }

        let (full_res, iso_res) = tokio::join!(
            google_romanize_texts(&all_lines),
            google_romanize_texts(&all_syllables)
        );
        let full_lines = full_res?;
        let iso_syls = iso_res?;

        let mut global_idx = 0usize;
        let mut rom_texts = Vec::with_capacity(out.lines.len());
        let mut rom_chunks = Vec::with_capacity(out.lines.len());

        for (i, line) in out.lines.iter().enumerate() {
            let count = line_counts[i];
            let guides = &iso_syls[global_idx..global_idx + count];
            let orig_syls: Vec<String> = line
                .words
                .iter()
                .map(|w| {
                    let mut s = w.content.clone();
                    if w.has_trailing_whitespace {
                        s.push(' ');
                    }
                    s
                })
                .collect();
            global_idx += count;

            if count > 0 && !is_purely_latin_script(&line.content) {
                let aligned = align_romanization_anchors(&full_lines[i], guides, &orig_syls);
                rom_texts.push(Some(aligned.concat()));
                rom_chunks.push(Some(aligned));
            } else if !is_purely_latin_script(&line.content) {
                rom_texts.push(Some(full_lines[i].clone()));
                rom_chunks.push(None);
            } else {
                rom_texts.push(None);
                rom_chunks.push(None);
            }
        }
        apply_romanized_results_to_parsed(&mut out, &rom_texts, &rom_chunks);
    } else {
        let texts: Vec<String> = out.lines.iter().map(|l| l.content.clone()).collect();
        let roms = google_romanize_texts(&texts).await?;
        let rom_texts: Vec<Option<String>> = roms.into_iter().map(Some).collect();
        let rom_chunks = vec![None; out.lines.len()];
        apply_romanized_results_to_parsed(&mut out, &rom_texts, &rom_chunks);
    }

    Ok(out)
}

enum PlanItem {
    Passthrough {
        original_index: usize,
    },
    Api {
        api_index: usize,
        original_index: usize,
    },
}

fn prepare_ai_romanization_input(
    lines: &[LyricLine],
    target_script: &str,
) -> (Vec<ApiRomLine>, Vec<PlanItem>) {
    let mut lyrics_for_api = Vec::new();
    let mut plan = Vec::with_capacity(lines.len());
    let mut dedup: HashMap<String, usize> = HashMap::new();

    for (orig_idx, line) in lines.iter().enumerate() {
        if line.content.trim().is_empty() || is_in_target_script(&line.content, target_script) {
            plan.push(PlanItem::Passthrough {
                original_index: orig_idx,
            });
            continue;
        }
        let chunks: Option<Vec<ApiChunk>> = if !line.words.is_empty() {
            Some(
                line.words
                    .iter()
                    .enumerate()
                    .map(|(ci, w)| {
                        let mut text = w.content.clone();
                        if w.has_trailing_whitespace {
                            text.push(' ');
                        }
                        ApiChunk {
                            text,
                            chunk_index: ci,
                        }
                    })
                    .collect(),
            )
        } else {
            None
        };

        let key = serde_json::to_string(&(&line.content, &chunks)).unwrap_or_default();
        if let Some(&api_idx) = dedup.get(&key) {
            plan.push(PlanItem::Api {
                api_index: api_idx,
                original_index: orig_idx,
            });
        } else {
            let api_idx = lyrics_for_api.len();
            lyrics_for_api.push(ApiRomLine {
                text: line.content.clone(),
                original_line_index: api_idx,
                chunk: chunks,
            });
            dedup.insert(key, api_idx);
            plan.push(PlanItem::Api {
                api_index: api_idx,
                original_index: orig_idx,
            });
        }
    }

    (lyrics_for_api, plan)
}

fn build_romanization_schema(has_any_chunks: bool) -> Value {
    let mut item_props = json!({
        "text": { "type": "STRING" },
        "original_line_index": { "type": "INTEGER" }
    });
    if has_any_chunks {
        item_props["chunk"] = json!({
            "type": "ARRAY",
            "nullable": true,
            "items": {
                "type": "OBJECT",
                "properties": {
                    "text": { "type": "STRING" },
                    "chunkIndex": { "type": "INTEGER" }
                },
                "required": ["text", "chunkIndex"]
            }
        });
    }
    json!({
        "type": "OBJECT",
        "properties": {
            "romanized_lyrics": {
                "type": "ARRAY",
                "items": {
                    "type": "OBJECT",
                    "properties": item_props,
                    "required": ["text", "original_line_index"]
                }
            }
        },
        "required": ["romanized_lyrics"]
    })
}

fn is_ai_romanized_line_valid(orig: &ApiRomLine, ret: &Value, target_script: &str) -> bool {
    let Some(text) = ret.get("text").and_then(Value::as_str) else {
        return false;
    };
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == orig.text.trim() {
        return false;
    }
    if target_script == "latin" {
        if !is_purely_latin_script(trimmed) {
            return false;
        }
    } else if !contains_script(trimmed, target_script) {
        return false;
    }
    if let Some(ref orig_chunks) = orig.chunk
        && !orig_chunks.is_empty()
    {
        let Some(ret_chunks) = ret.get("chunk").and_then(Value::as_array) else {
            return false;
        };
        if ret_chunks.is_empty() {
            return false;
        }
        for c in ret_chunks {
            let Some(ct) = c.get("text").and_then(Value::as_str) else {
                return false;
            };
            if ct.trim().is_empty() {
                return false;
            }
            if target_script == "latin" {
                if !is_purely_latin_script(ct) {
                    return false;
                }
            } else if !contains_script(ct, target_script) {
                return false;
            }
        }
    }
    true
}

fn extract_romanized_array(parsed: &Value) -> Vec<Value> {
    if let Some(arr) = parsed.as_array() {
        return arr.clone();
    }
    parsed
        .get("romanized_lyrics")
        .or_else(|| parsed.get("fixed_lines"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn assemble_ai_romanized_parsed(
    parsed: &ParsedLyrics,
    lyrics_for_api: &[ApiRomLine],
    plan: &[PlanItem],
    valid_map: &HashMap<usize, Value>,
) -> ParsedLyrics {
    let mut aligned_texts: Vec<Option<String>> = vec![None; lyrics_for_api.len()];
    let mut aligned_chunks: Vec<Option<Vec<String>>> = vec![None; lyrics_for_api.len()];

    for (idx, orig) in lyrics_for_api.iter().enumerate() {
        let Some(ret) = valid_map.get(&idx) else {
            continue;
        };
        let chunk_texts: Vec<String> = ret
            .get("chunk")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.get("text").and_then(Value::as_str))
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let full_rom = ret
            .get("text")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| chunk_texts.join(""));

        if let Some(ref orig_chunks) = orig.chunk
            && !orig_chunks.is_empty()
        {
            let orig_syls: Vec<String> = orig_chunks.iter().map(|c| c.text.clone()).collect();
            let guides = if chunk_texts.len() == orig_syls.len() {
                chunk_texts
            } else {
                orig_syls.clone()
            };
            let aligned = align_romanization_anchors(&full_rom, &guides, &orig_syls);
            aligned_texts[idx] = Some(aligned.concat());
            aligned_chunks[idx] = Some(aligned);
            continue;
        }
        aligned_texts[idx] = Some(full_rom);
    }

    let mut line_texts = vec![None; parsed.lines.len()];
    let mut line_chunks = vec![None; parsed.lines.len()];

    for item in plan {
        match *item {
            PlanItem::Passthrough { original_index } => {
                line_texts[original_index] = None;
                line_chunks[original_index] = None;
            }
            PlanItem::Api {
                api_index,
                original_index,
            } => {
                line_texts[original_index] = aligned_texts[api_index].clone();
                line_chunks[original_index] = aligned_chunks[api_index].clone();
            }
        }
    }

    let mut out = parsed.clone();
    apply_romanized_results_to_parsed(&mut out, &line_texts, &line_chunks);
    out
}

async fn gemini_romanize_parsed(
    parsed: &ParsedLyrics,
    target_lang: &str,
    target_script: &str,
    config: &LyricsConfig,
    query: Option<&TrackLyricsQuery>,
) -> Result<ParsedLyrics, String> {
    let api_key = config.gemini_api_key.trim();
    if api_key.is_empty() {
        return Err("Gemini API Key is missing.".to_owned());
    }
    let model = if !config.gemini_romanization_model.trim().is_empty() {
        config.gemini_romanization_model.trim()
    } else if !config.gemini_model.trim().is_empty() {
        config.gemini_model.trim()
    } else {
        "gemini-2.5-flash"
    };

    let (lyrics_for_api, plan) = prepare_ai_romanization_input(&parsed.lines, target_script);
    if lyrics_for_api.is_empty() {
        return Ok(parsed.clone());
    }
    let has_any_chunks = lyrics_for_api
        .iter()
        .any(|l| l.chunk.as_ref().is_some_and(|c| !c.is_empty()));

    let input_json =
        serde_json::to_string_pretty(&lyrics_for_api).unwrap_or_else(|_| "[]".to_owned());
    let initial_prompt = create_romanization_prompt(
        config,
        &input_json,
        has_any_chunks,
        query,
        target_lang,
        target_script,
    );
    let schema = build_romanization_schema(has_any_chunks);
    let is_gemma = model.to_ascii_lowercase().contains("gemma");
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
    );

    let mut contents = vec![json!({ "role": "user", "parts": [{ "text": initial_prompt }] })];
    let mut valid_map: HashMap<usize, Value> = HashMap::new();
    let mut last_broken: Vec<usize> = Vec::new();
    let mut last_err: Option<String> = None;

    for attempt in 1..=3 {
        let gen_cfg = if !is_gemma {
            json!({
                "temperature": 0.0,
                "response_mime_type": "application/json",
                "responseSchema": schema
            })
        } else {
            json!({ "temperature": 0.0 })
        };
        let body = json!({
            "contents": contents,
            "generation_config": gen_cfg
        });

        let call_res = async {
            let resp = TRANS_HTTP_CLIENT
                .post(&url)
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("Gemini romanize request failed: {e}"))?;
            if !resp.status().is_success() {
                let status = resp.status();
                let err_txt = resp.text().await.unwrap_or_default();
                return Err(format!("Gemini romanize error {status}: {err_txt}"));
            }
            let data: Value = resp
                .json()
                .await
                .map_err(|e| format!("Gemini romanize parse failed: {e}"))?;
            if let Some(reason) = data
                .get("promptFeedback")
                .and_then(|f| f.get("blockReason"))
                .and_then(Value::as_str)
            {
                return Err(format!("Gemini blocked request: {reason}"));
            }
            data.get("candidates")
                .and_then(Value::as_array)
                .and_then(|c| c.first())
                .and_then(|c| c.get("content"))
                .and_then(|c| c.get("parts"))
                .and_then(Value::as_array)
                .and_then(|p| p.first())
                .and_then(|p| p.get("text"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| "Gemini returned empty romanization".to_owned())
        }
        .await;

        let raw_text = match call_res {
            Ok(t) => t,
            Err(e) => {
                last_err = Some(e);
                if attempt == 3 && valid_map.is_empty() {
                    return Err(last_err.unwrap());
                }
                continue;
            }
        };

        let cleaned = clean_json_output(&raw_text);
        let parsed_json: Value = match serde_json::from_str(&cleaned) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(format!("Invalid JSON: {e}"));
                if attempt < 3 {
                    contents.push(json!({ "role": "model", "parts": [{ "text": raw_text }] }));
                    contents.push(json!({
                        "role": "user",
                        "parts": [{ "text": format!("Your previous response was not valid JSON. Error: {e}") }]
                    }));
                    continue;
                }
                if valid_map.is_empty() {
                    return Err(last_err.unwrap());
                }
                break;
            }
        };

        let returned = extract_romanized_array(&parsed_json);
        for (i, ret_line) in returned.iter().enumerate() {
            let line_idx = ret_line
                .get("original_line_index")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .or_else(|| {
                    if returned.len() == lyrics_for_api.len() {
                        Some(i)
                    } else if !last_broken.is_empty() && returned.len() == last_broken.len() {
                        Some(last_broken[i])
                    } else {
                        None
                    }
                });
            if let Some(idx) = line_idx
                && idx < lyrics_for_api.len()
                && is_ai_romanized_line_valid(&lyrics_for_api[idx], ret_line, target_script)
            {
                valid_map.insert(idx, ret_line.clone());
            }
        }

        let broken: Vec<usize> = (0..lyrics_for_api.len())
            .filter(|i| !valid_map.contains_key(i))
            .collect();
        last_broken = broken.clone();

        if broken.is_empty() {
            break;
        }
        if attempt < 3 {
            let broken_items: Vec<&ApiRomLine> =
                broken.iter().map(|&i| &lyrics_for_api[i]).collect();
            let broken_json =
                serde_json::to_string_pretty(&broken_items).unwrap_or_else(|_| "[]".to_owned());
            contents.push(json!({ "role": "model", "parts": [{ "text": raw_text }] }));
            contents.push(json!({
                "role": "user",
                "parts": [{
                    "text": format!(
                        "Return ONLY the transliteration for these broken line(s) in JSON with \"romanized_lyrics\":\n{broken_json}\nEvery item MUST preserve original_line_index and be fully transliterated into \"{target_script}\"."
                    )
                }]
            }));
        }
    }

    if valid_map.is_empty() {
        return Err(
            last_err.unwrap_or_else(|| "Gemini romanization produced no valid lines".to_owned())
        );
    }

    Ok(assemble_ai_romanized_parsed(
        parsed,
        &lyrics_for_api,
        &plan,
        &valid_map,
    ))
}

async fn openrouter_romanize_parsed(
    parsed: &ParsedLyrics,
    target_lang: &str,
    target_script: &str,
    config: &LyricsConfig,
    query: Option<&TrackLyricsQuery>,
) -> Result<ParsedLyrics, String> {
    let api_key = config.open_router_api_key.trim();
    if api_key.is_empty() {
        return Err("OpenRouter API Key is missing.".to_owned());
    }
    let model = if config.open_router_model.trim().is_empty() {
        "google/gemini-2.0-flash-001"
    } else {
        config.open_router_model.trim()
    };

    let (lyrics_for_api, plan) = prepare_ai_romanization_input(&parsed.lines, target_script);
    if lyrics_for_api.is_empty() {
        return Ok(parsed.clone());
    }
    let has_any_chunks = lyrics_for_api
        .iter()
        .any(|l| l.chunk.as_ref().is_some_and(|c| !c.is_empty()));

    let input_json =
        serde_json::to_string_pretty(&lyrics_for_api).unwrap_or_else(|_| "[]".to_owned());
    let mut prompt = create_romanization_prompt(
        config,
        &input_json,
        has_any_chunks,
        query,
        target_lang,
        target_script,
    );
    prompt.push_str("\n\nIMPORTANT: Return PURE JSON only. No markdown formatting.");

    let mut messages = vec![
        json!({
            "role": "system",
            "content": "You are a helpful assistant that provides phonetic romanization for song lyrics. YOU MUST RETURN VALID JSON."
        }),
        json!({
            "role": "user",
            "content": prompt
        }),
    ];

    let mut valid_map: HashMap<usize, Value> = HashMap::new();
    let mut last_broken: Vec<usize> = Vec::new();
    let mut last_err: Option<String> = None;

    for attempt in 1..=3 {
        let body = json!({
            "model": model,
            "messages": messages,
            "response_format": { "type": "json_object" }
        });
        let call_res = async {
            let resp = TRANS_HTTP_CLIENT
                .post("https://openrouter.ai/api/v1/chat/completions")
                .header("Authorization", format!("Bearer {api_key}"))
                .header("HTTP-Referer", "https://github.com/ibratabian17/YouLyPlus")
                .header("X-Title", "AMuseic")
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("OpenRouter romanize request failed: {e}"))?;
            if !resp.status().is_success() {
                let status = resp.status();
                let err_txt = resp.text().await.unwrap_or_default();
                return Err(format!("OpenRouter romanize error {status}: {err_txt}"));
            }
            let data: Value = resp
                .json()
                .await
                .map_err(|e| format!("OpenRouter romanize parse failed: {e}"))?;
            data.get("choices")
                .and_then(Value::as_array)
                .and_then(|c| c.first())
                .and_then(|c| c.get("message"))
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| "OpenRouter returned empty romanization".to_owned())
        }
        .await;

        let raw_text = match call_res {
            Ok(t) => t,
            Err(e) => {
                last_err = Some(e);
                if attempt == 3 && valid_map.is_empty() {
                    return Err(last_err.unwrap());
                }
                continue;
            }
        };

        let cleaned = clean_json_output(&raw_text);
        let parsed_json: Value = match serde_json::from_str(&cleaned) {
            Ok(v) => v,
            Err(e) => {
                last_err = Some(format!("Invalid JSON: {e}"));
                if attempt < 3 {
                    messages.push(json!({ "role": "assistant", "content": raw_text }));
                    messages.push(json!({
                        "role": "user",
                        "content": format!("Your previous response was not valid JSON. Error: {e}")
                    }));
                    continue;
                }
                if valid_map.is_empty() {
                    return Err(last_err.unwrap());
                }
                break;
            }
        };

        let returned = extract_romanized_array(&parsed_json);
        for (i, ret_line) in returned.iter().enumerate() {
            let line_idx = ret_line
                .get("original_line_index")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .or_else(|| {
                    if returned.len() == lyrics_for_api.len() {
                        Some(i)
                    } else if !last_broken.is_empty() && returned.len() == last_broken.len() {
                        Some(last_broken[i])
                    } else {
                        None
                    }
                });
            if let Some(idx) = line_idx
                && idx < lyrics_for_api.len()
                && is_ai_romanized_line_valid(&lyrics_for_api[idx], ret_line, target_script)
            {
                valid_map.insert(idx, ret_line.clone());
            }
        }

        let broken: Vec<usize> = (0..lyrics_for_api.len())
            .filter(|i| !valid_map.contains_key(i))
            .collect();
        last_broken = broken.clone();

        if broken.is_empty() {
            break;
        }
        if attempt < 3 {
            let broken_items: Vec<&ApiRomLine> =
                broken.iter().map(|&i| &lyrics_for_api[i]).collect();
            let broken_json =
                serde_json::to_string_pretty(&broken_items).unwrap_or_else(|_| "[]".to_owned());
            messages.push(json!({ "role": "assistant", "content": raw_text }));
            messages.push(json!({
                "role": "user",
                "content": format!(
                    "Return ONLY the transliteration for these broken line(s) in JSON with \"romanized_lyrics\":\n{broken_json}\nEvery item MUST preserve original_line_index and be fully transliterated into \"{target_script}\"."
                )
            }));
        }
    }

    if valid_map.is_empty() {
        return Err(last_err
            .unwrap_or_else(|| "OpenRouter romanization produced no valid lines".to_owned()));
    }

    Ok(assemble_ai_romanized_parsed(
        parsed,
        &lyrics_for_api,
        &plan,
        &valid_map,
    ))
}

fn resolve_target_lang(config: &LyricsConfig, app_lang: &str) -> String {
    if config.override_translate_target {
        let custom = config.custom_translate_target.trim();
        if !custom.is_empty() && !custom.eq_ignore_ascii_case("auto") {
            return custom.to_owned();
        }
    }
    let fallback = app_lang.trim();
    if fallback.is_empty() {
        "en".to_owned()
    } else {
        fallback.to_owned()
    }
}

fn resolve_romanization_providers(config: &LyricsConfig, target_script: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |name: &str| {
        let low = name.trim().to_ascii_lowercase();
        if !low.is_empty() && seen.insert(low.clone()) {
            candidates.push(low);
        }
    };

    let selected = if config.romanization_provider.trim().is_empty() {
        "offline"
    } else {
        config.romanization_provider.trim()
    };
    let is_ai =
        selected.eq_ignore_ascii_case("gemini") || selected.eq_ignore_ascii_case("openrouter");

    if target_script != "latin" {
        if is_ai {
            push(selected);
        }
        if !config.gemini_api_key.trim().is_empty() {
            push("gemini");
        }
        if !config.open_router_api_key.trim().is_empty() {
            push("openrouter");
        }
    } else {
        push(selected);
        push("offline");
        push("google");
    }

    candidates
}

pub async fn translate_parsed_lyrics(
    parsed: &ParsedLyrics,
    song_id: &str,
    source_provider: &str,
    query: Option<&TrackLyricsQuery>,
    app_lang: &str,
    config: &LyricsConfig,
    force_reload: bool,
) -> Result<ParsedLyrics, String> {
    if parsed.lines.is_empty() {
        return Err("No lyrics to translate".to_owned());
    }

    let target_lang = resolve_target_lang(config, app_lang);
    let provider_name = config.translation_provider.trim().to_ascii_lowercase();
    let provider_key = if provider_name.is_empty() {
        "google"
    } else {
        provider_name.as_str()
    };
    let cache_key = format!(
        "tr|{song_id}|{source_provider}|{provider_key}|{target_lang}|{}|{}",
        config.gemini_model, config.open_router_model
    );
    let ttl = config.cache_ttl_secs();

    if !force_reload && let Some(cached) = get_cached_translation(&cache_key, ttl) {
        return Ok(cached);
    }

    let mut lines_to_translate = Vec::new();
    let mut indices_to_translate = Vec::new();
    let mut final_translations: Vec<Option<String>> = vec![None; parsed.lines.len()];

    for (idx, line) in parsed.lines.iter().enumerate() {
        if !config.override_translate_target
            && let Some(ref existing) = line.translation
            && !existing.trim().is_empty()
        {
            final_translations[idx] = Some(existing.clone());
            continue;
        }
        if line.content.trim().is_empty() {
            continue;
        }
        lines_to_translate.push(line.content.clone());
        indices_to_translate.push(idx);
    }

    if !lines_to_translate.is_empty() {
        let fetched = match provider_key {
            "gemini" => {
                gemini_translate_lines(&lines_to_translate, &target_lang, config, query).await
            }
            "openrouter" => {
                openrouter_translate_lines(&lines_to_translate, &target_lang, config, query).await
            }
            "deepl" => {
                deepl_translate_lines(&lines_to_translate, &target_lang, &config.deepl_api_key)
                    .await
            }
            "deepl-keyless" => {
                deepl_keyless_translate_lines(&lines_to_translate, &target_lang).await
            }
            _ => google_translate_lines(&lines_to_translate, &target_lang).await,
        };

        let translations = match fetched {
            Ok(v) => v,
            Err(err) => {
                tracing::warn!(
                    target: "amuseic",
                    scope = "lyrics_translation",
                    "Translation with {provider_key} failed ({err}), falling back to Google"
                );
                if provider_key != "google" {
                    google_translate_lines(&lines_to_translate, &target_lang).await?
                } else {
                    return Err(err);
                }
            }
        };

        for (i, tr) in translations.into_iter().enumerate() {
            if let Some(&orig_idx) = indices_to_translate.get(i) {
                let trimmed = tr.trim();
                if !trimmed.is_empty() {
                    final_translations[orig_idx] = Some(trimmed.to_owned());
                }
            }
        }
    }

    let mut out = parsed.clone();
    let mut any_tr = false;
    for (idx, line) in out.lines.iter_mut().enumerate() {
        if let Some(ref tr) = final_translations[idx] {
            line.translation = Some(tr.clone());
            any_tr = true;
        }
    }
    if any_tr {
        let by_key: HashMap<String, Option<String>> = out
            .lines
            .iter()
            .map(|l| (l.key.clone(), l.translation.clone()))
            .collect();
        for verse in &mut out.verses {
            for vline in &mut verse.lines {
                if let Some(tr) = by_key.get(&vline.key) {
                    vline.translation = tr.clone();
                }
            }
        }
        out.has_translations = true;
        out.is_translation_automatically_created = Some(true);
    }

    put_cached_translation(&cache_key, &out, ttl);
    Ok(out)
}

pub async fn romanize_parsed_lyrics(
    parsed: &ParsedLyrics,
    song_id: &str,
    source_provider: &str,
    query: Option<&TrackLyricsQuery>,
    app_lang: &str,
    config: &LyricsConfig,
    force_reload: bool,
) -> Result<ParsedLyrics, String> {
    if parsed.lines.is_empty() {
        return Err("No lyrics to transliterate".to_owned());
    }

    let target_script = {
        let s = config
            .transliteration_target_script
            .trim()
            .to_ascii_lowercase();
        if s.is_empty() { "latin".to_owned() } else { s }
    };

    let provider_is_offline = config.romanization_provider.trim().is_empty()
        || config
            .romanization_provider
            .trim()
            .eq_ignore_ascii_case("offline");
    let is_auto_created = parsed.is_transliteration_automatically_created == Some(true);
    if target_script == "latin"
        && parsed.has_transliterations
        && !force_reload
        && (!is_auto_created || provider_is_offline)
    {
        return Ok(parsed.clone());
    }

    let target_lang = resolve_target_lang(config, app_lang);
    let provider_key = config.romanization_provider.trim().to_ascii_lowercase();
    let cache_key = format!(
        "rm|{song_id}|{source_provider}|{provider_key}|{target_script}|{target_lang}|{}|{}",
        config.gemini_romanization_model, config.open_router_model
    );
    let ttl = config.cache_ttl_secs();

    if !force_reload && let Some(cached) = get_cached_translation(&cache_key, ttl) {
        return Ok(cached);
    }

    let candidates = resolve_romanization_providers(config, &target_script);
    let mut last_err: Option<String> = None;

    for candidate in candidates {
        let attempt = match candidate.as_str() {
            "offline" => {
                if target_script != "latin" {
                    Err("Offline romanizer only supports Latin script.".to_owned())
                } else {
                    let mut out = parsed.clone();
                    if apply_offline_romanization(&mut out.lines, &mut out.verses) {
                        out.has_transliterations = true;
                        out.is_transliteration_automatically_created = Some(true);
                        Ok(out)
                    } else {
                        Err("Offline romanizer produced no changes".to_owned())
                    }
                }
            }
            "google" => google_romanize_parsed(parsed, &target_script).await,
            "gemini" => {
                gemini_romanize_parsed(parsed, &target_lang, &target_script, config, query).await
            }
            "openrouter" => {
                openrouter_romanize_parsed(parsed, &target_lang, &target_script, config, query)
                    .await
            }
            _ => Err(format!("Unknown romanization provider: {candidate}")),
        };

        match attempt {
            Ok(out) => {
                put_cached_translation(&cache_key, &out, ttl);
                return Ok(out);
            }
            Err(err) => {
                tracing::warn!(
                    target: "amuseic",
                    scope = "lyrics_translation",
                    "Romanization with {candidate} failed ({err}), trying next provider"
                );
                last_err = Some(err);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| {
        if target_script != "latin" {
            format!(
                "Transliteration into \"{target_script}\" requires Gemini or OpenRouter API key."
            )
        } else {
            "Romanization failed: no provider available.".to_owned()
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levenshtein_distance_handles_ascii_empty_and_unicode() {
        assert_eq!(levenshtein_distance("", ""), 0);
        assert_eq!(levenshtein_distance("abc", ""), 3);
        assert_eq!(levenshtein_distance("", "abc"), 3);
        assert_eq!(levenshtein_distance("kitten", "sitting"), 3);
        assert_eq!(levenshtein_distance("さくら", "さきら"), 1);
    }

    #[test]
    fn calculate_match_cost_handles_empty_latin_and_non_latin() {
        assert_eq!(calculate_match_cost("   ", "sa", false), 50.0);
        assert_eq!(calculate_match_cost("sa ", "sa", false), -0.5);
        // Latin mode heavily penalizes edit distance
        assert!(calculate_match_cost("hello", "world", true) > 100.0);
    }

    #[test]
    fn align_romanization_anchors_handles_empty_and_syllable_alignment() {
        assert!(align_romanization_anchors("sakura", &[], &[]).is_empty());
        assert_eq!(
            align_romanization_anchors("", &["sa".into(), "ku".into()], &[]),
            vec!["".to_string(), "".to_string()]
        );

        let guides = vec!["sa".to_string(), "ku".to_string(), "ra".to_string()];
        let orig = vec!["さ".to_string(), "く".to_string(), "ら".to_string()];
        assert_eq!(
            align_romanization_anchors("sakura", &guides, &orig),
            vec!["sa".to_string(), "ku".to_string(), "ra".to_string()]
        );

        let mixed_guides = vec!["love ".to_string(), "sa".to_string(), "ra".to_string()];
        let mixed_orig = vec!["love".to_string(), "さ".to_string(), "ら".to_string()];
        let aligned = align_romanization_anchors("love sara", &mixed_guides, &mixed_orig);
        assert_eq!(aligned.len(), 3);
        assert_eq!(aligned.concat(), "love sara");
    }
}
