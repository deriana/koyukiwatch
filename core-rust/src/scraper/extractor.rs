use std::time::Duration;

use scraper::{Html, Selector};
use url::Url;

use crate::models::{RemoteSubtitle, StreamSource};

/// Converts known file-host preview pages into ad-free direct file/stream URLs.
/// - `https://pixeldrain.com/u/{id}` -> `https://pixeldrain.com/api/file/{id}`
/// - `https://drive.usercontent.google.com/download?id=...` -> ensures `&confirm=t`
pub fn normalize_direct_host_url(raw_url: &str) -> (String, bool) {
    let trimmed = raw_url.trim();
    if let Ok(mut parsed) = Url::parse(trimmed) {
        let host = parsed.host_str().unwrap_or_default().to_lowercase();

        // Pixeldrain direct file API (returns video/mp4 or archive directly with zero ads)
        if host == "pixeldrain.com" || host == "www.pixeldrain.com" {
            let path = parsed.path().trim_matches('/');
            if let Some(id) = path.strip_prefix("u/") {
                let clean_id = id.split('/').next().unwrap_or_default();
                if !clean_id.is_empty() {
                    return (format!("https://pixeldrain.com/api/file/{clean_id}"), true);
                }
            }
            if path.starts_with("api/file/") {
                return (trimmed.to_string(), true);
            }
        }

        // Google Drive direct download confirmation bypass for virus-scan warning
        if host == "drive.usercontent.google.com" && parsed.path().starts_with("/download") {
            let has_confirm = parsed.query_pairs().any(|(k, _)| k == "confirm");
            if !has_confirm {
                parsed.query_pairs_mut().append_pair("confirm", "t");
            }
            return (parsed.to_string(), true);
        }
    }
    (trimmed.to_string(), false)
}

/// Follows a single HTTP 301/302 redirect (e.g. `link.desustream.com/?id=...`) without downloading the destination body.
pub async fn unwrap_single_redirect(url: &str, user_agent: &str, referer: Option<&str>) -> String {
    let Ok(no_redir_client) = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .user_agent(user_agent)
        .build()
    else {
        return url.to_string();
    };

    let mut req = no_redir_client.get(url);
    if let Some(r) = referer {
        req = req.header("Referer", r);
    }
    if let Ok(resp) = req.send().await {
        if resp.status().is_redirection() {
            if let Some(loc) = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
            {
                if let Ok(base) = Url::parse(url) {
                    if let Ok(joined) = base.join(loc.trim()) {
                        return joined.to_string();
                    }
                }
                return loc.trim().to_string();
            }
        }
    }
    url.to_string()
}

/// Extracts quality label (e.g. "1080p", "720p", "480p", "360p") from a quality heading or URL.
pub fn parse_quality_label(input: &str) -> String {
    infer_quality(input).to_string()
}

/// Extracts direct `.mp4` / `.m3u8` stream URLs and `.srt` / `.vtt` subtitles from an HTML page.
pub fn extract_streams_from_html(
    html: &str,
    page_url: &str,
    user_agent: &str,
) -> Vec<StreamSource> {
    let document = Html::parse_document(html);
    let base = Url::parse(page_url).ok();

    let mut subtitles = Vec::new();
    if let Ok(track_sel) = Selector::parse("track[src]") {
        for el in document.select(&track_sel) {
            if let Some(src) = el.value().attr("src") {
                let resolved = resolve_url(base.as_ref(), src);
                let lower = resolved.to_lowercase();
                if lower.ends_with(".srt") || lower.ends_with(".vtt") {
                    let format = if lower.ends_with(".vtt") { "vtt" } else { "srt" };
                    let language = el
                        .value()
                        .attr("srclang")
                        .or_else(|| el.value().attr("label"))
                        .unwrap_or("und")
                        .to_string();
                    subtitles.push(RemoteSubtitle {
                        url: resolved,
                        language,
                        format: format.to_string(),
                    });
                }
            }
        }
    }

    let mut seen_urls = std::collections::HashSet::new();
    let mut candidate_urls = Vec::new();

    // 1. Check <video src="..."> and <source src="...">
    if let Ok(sel) = Selector::parse("video[src], video source[src], source[src]") {
        for el in document.select(&sel) {
            if let Some(src) = el.value().attr("src") {
                let resolved = resolve_url(base.as_ref(), src);
                if is_media_stream_url(&resolved) && seen_urls.insert(resolved.clone()) {
                    let quality = el
                        .value()
                        .attr("label")
                        .or_else(|| el.value().attr("data-quality"))
                        .unwrap_or_else(|| infer_quality(&resolved))
                        .to_string();
                    candidate_urls.push((resolved, quality));
                }
            }
        }
    }

    // 2. Scan inline scripts / attributes for direct .mp4 or .m3u8 URLs
    if let Ok(re) = regex::Regex::new(r#"https?://[^\s"'<>\\]+\.(?:mp4|m3u8)(?:\?[^\s"'<>\\]*)?"#) {
        for mat in re.find_iter(html) {
            let found = mat.as_str().to_string();
            if seen_urls.insert(found.clone()) {
                let quality = infer_quality(&found).to_string();
                candidate_urls.push((found, quality));
            }
        }
    }

    let mut headers = std::collections::HashMap::new();
    headers.insert("Referer".to_string(), page_url.to_string());
    headers.insert("User-Agent".to_string(), user_agent.to_string());

    candidate_urls
        .into_iter()
        .map(|(stream_url, quality)| {
            let is_hls = stream_url.to_lowercase().contains(".m3u8");
            StreamSource {
                stream_url,
                quality,
                is_hls,
                headers: headers.clone(),
                subtitles: subtitles.clone(),
            }
        })
        .collect()
}

fn resolve_url(base: Option<&Url>, raw: &str) -> String {
    if let Some(b) = base {
        if let Ok(joined) = b.join(raw.trim()) {
            return joined.to_string();
        }
    }
    raw.trim().to_string()
}

fn is_media_stream_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains(".mp4") || lower.contains(".m3u8")
}

fn infer_quality(url: &str) -> &'static str {
    let lower = url.to_lowercase();
    if lower.contains("1080p") || lower.contains("1080") {
        "1080p"
    } else if lower.contains("720p") || lower.contains("720") {
        "720p"
    } else if lower.contains("480p") || lower.contains("480") {
        "480p"
    } else if lower.contains("360p") || lower.contains("360") {
        "360p"
    } else {
        "auto"
    }
}
