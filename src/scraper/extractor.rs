use scraper::{Html, Selector};
use url::Url;

use crate::models::{RemoteSubtitle, StreamSource};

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
    } else {
        "auto"
    }
}
