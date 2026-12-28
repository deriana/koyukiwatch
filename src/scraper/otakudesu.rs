use std::collections::HashMap;

use scraper::{Html, Selector};
use serde::Deserialize;
use url::Url;

use crate::error::CoreError;
use crate::models::{
    BatchQualityGroup, DownloadMirrorLink, EpisodeEntry, EpisodeStreamInfo, GenreItem,
    HomeCardItem, MediaDetailResponse, MirrorStreamOption, ScheduleDay, ScheduleEntry,
};
use crate::scraper::extractor::extract_streams_from_html;
use crate::scraper::generic::stable_media_id;

const OTAKUDESU_NONCE_ACTION: &str = "aa1208d27f29ca340c92c66d1926f13f";
const OTAKUDESU_MIRROR_ACTION: &str = "2a3505c93b0035d3f455df82bf976b84";

#[derive(Debug, Deserialize)]
struct AjaxStringResponse {
    data: Option<String>,
}

/// Parses Otakudesu home `.venz` blocks into `(ongoing, complete)` card lists.
pub fn parse_home_sections(
    html: &str,
    base_url: &str,
    source_id: &str,
) -> (Vec<HomeCardItem>, Vec<HomeCardItem>) {
    let document = Html::parse_document(html);
    let Ok(venz_sel) = Selector::parse("div.venz") else {
        return (Vec::new(), Vec::new());
    };
    let mut sections = document.select(&venz_sel);
    let ongoing = sections
        .next()
        .map(|el| parse_venz_element(&el, base_url, source_id))
        .unwrap_or_default();
    let complete = sections
        .next()
        .map(|el| parse_venz_element(&el, base_url, source_id))
        .unwrap_or_default();
    (ongoing, complete)
}

/// Parses a single `.venz` listing page (such as `/ongoing-anime/` or `/complete-anime/`).
pub fn parse_venz_list(html: &str, base_url: &str, source_id: &str) -> Vec<HomeCardItem> {
    let document = Html::parse_document(html);
    let Ok(venz_sel) = Selector::parse("div.venz") else {
        return Vec::new();
    };
    let mut all = Vec::new();
    for venz in document.select(&venz_sel) {
        all.extend(parse_venz_element(&venz, base_url, source_id));
    }
    all
}

fn parse_venz_element(
    venz: &scraper::ElementRef<'_>,
    base_url: &str,
    source_id: &str,
) -> Vec<HomeCardItem> {
    let (Ok(li_sel), Ok(a_sel), Ok(title_sel), Ok(img_sel), Ok(ep_sel), Ok(tipe_sel), Ok(date_sel)) = (
        Selector::parse("ul > li"),
        Selector::parse("div.thumb > a"),
        Selector::parse("h2.jdlflm"),
        Selector::parse("div.thumbz img"),
        Selector::parse("div.epz"),
        Selector::parse("div.epztipe"),
        Selector::parse("div.newnime"),
    ) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for li in venz.select(&li_sel) {
        let Some(href) = li.select(&a_sel).next().and_then(|a| a.value().attr("href")) else {
            continue;
        };
        let page_url = resolve_url(base_url, href);
        let raw_title = li
            .select(&title_sel)
            .next()
            .map(clean_text)
            .unwrap_or_default();
        if raw_title.is_empty() {
            continue;
        }
        let thumbnail_url = li
            .select(&img_sel)
            .next()
            .and_then(|img| img.value().attr("src").or_else(|| img.value().attr("data-src")))
            .map(|src| resolve_url(base_url, src));
        let badge = li.select(&ep_sel).next().map(clean_text).filter(|s| !s.is_empty());
        let day_or_score = li.select(&tipe_sel).next().map(clean_text).filter(|s| !s.is_empty());
        let date = li.select(&date_sel).next().map(clean_text).filter(|s| !s.is_empty());
        let subtitle_meta = match (day_or_score, date) {
            (Some(a), Some(b)) => Some(format!("{a} • {b}")),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };

        items.push(HomeCardItem {
            media_id: stable_media_id(source_id, &page_url),
            source_id: source_id.to_string(),
            category: "anime".to_string(),
            raw_title,
            page_url,
            thumbnail_url,
            badge,
            subtitle_meta,
        });
    }
    items
}

/// Parses `/jadwal-rilis/` into daily schedule buckets (`Senin`..`Minggu`, `Random`).
pub fn parse_schedule(html: &str, base_url: &str, source_id: &str) -> Vec<ScheduleDay> {
    let document = Html::parse_document(html);
    let (Ok(day_sel), Ok(h2_sel), Ok(a_sel)) = (
        Selector::parse("div.kglist321"),
        Selector::parse("h2"),
        Selector::parse("ul li a"),
    ) else {
        return Vec::new();
    };

    let mut days = Vec::new();
    for block in document.select(&day_sel) {
        let day = block
            .select(&h2_sel)
            .next()
            .map(clean_text)
            .unwrap_or_default();
        if day.is_empty() {
            continue;
        }
        let mut entries = Vec::new();
        for a in block.select(&a_sel) {
            let Some(href) = a.value().attr("href") else {
                continue;
            };
            let title = clean_text(a);
            if title.is_empty() {
                continue;
            }
            let page_url = resolve_url(base_url, href);
            entries.push(ScheduleEntry {
                media_id: stable_media_id(source_id, &page_url),
                source_id: source_id.to_string(),
                title,
                page_url,
            });
        }
        days.push(ScheduleDay {
            day,
            items: entries,
        });
    }
    days
}

/// Parses `/genre-list/` (`ul.genres li a`).
pub fn parse_genre_list(html: &str, base_url: &str, source_id: &str) -> Vec<GenreItem> {
    let document = Html::parse_document(html);
    let Ok(a_sel) = Selector::parse("ul.genres li a") else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for a in document.select(&a_sel) {
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        let name = clean_text(a);
        if name.is_empty() {
            continue;
        }
        let url = resolve_url(base_url, href);
        let slug = extract_last_slug(&url);
        if !slug.is_empty() {
            items.push(GenreItem {
                slug,
                name,
                source_id: source_id.to_string(),
                category: "anime".to_string(),
                url,
            });
        }
    }
    items
}

/// Parses `/genres/{slug}/` cards (`div.col-anime-con`).
pub fn parse_genre_page(html: &str, base_url: &str, source_id: &str) -> Vec<HomeCardItem> {
    let document = Html::parse_document(html);
    let (Ok(card_sel), Ok(title_sel), Ok(img_sel), Ok(eps_sel), Ok(rating_sel), Ok(studio_sel)) = (
        Selector::parse("div.col-anime-con"),
        Selector::parse("div.col-anime-title a"),
        Selector::parse("div.col-anime-cover img"),
        Selector::parse("div.col-anime-eps"),
        Selector::parse("div.col-anime-rating"),
        Selector::parse("div.col-anime-studio"),
    ) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for card in document.select(&card_sel) {
        let Some(a) = card.select(&title_sel).next() else {
            continue;
        };
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        let raw_title = clean_text(a);
        if raw_title.is_empty() {
            continue;
        }
        let page_url = resolve_url(base_url, href);
        let thumbnail_url = card
            .select(&img_sel)
            .next()
            .and_then(|img| img.value().attr("src").or_else(|| img.value().attr("data-src")))
            .map(|src| resolve_url(base_url, src));
        let badge = card.select(&eps_sel).next().map(clean_text).filter(|s| !s.is_empty());
        let rating = card
            .select(&rating_sel)
            .next()
            .map(clean_text)
            .filter(|s| !s.is_empty());
        let studio = card
            .select(&studio_sel)
            .next()
            .map(clean_text)
            .filter(|s| !s.is_empty());
        let subtitle_meta = match (rating, studio) {
            (Some(r), Some(s)) => Some(format!("★ {r} • {s}")),
            (Some(r), None) => Some(format!("★ {r}")),
            (None, Some(s)) => Some(s),
            (None, None) => None,
        };

        items.push(HomeCardItem {
            media_id: stable_media_id(source_id, &page_url),
            source_id: source_id.to_string(),
            category: "anime".to_string(),
            raw_title,
            page_url,
            thumbnail_url,
            badge,
            subtitle_meta,
        });
    }
    items
}

/// Parses an Otakudesu anime detail page (`/anime/{slug}/`).
pub fn parse_detail(html: &str, page_url: &str, source_id: &str) -> MediaDetailResponse {
    let document = Html::parse_document(html);

    let raw_title = Selector::parse("div.jdlrx h1")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Untitled".to_string());

    let poster_url = Selector::parse("div.fotoanime > img")
        .ok()
        .and_then(|sel| {
            document
                .select(&sel)
                .next()
                .and_then(|img| img.value().attr("src"))
                .map(|src| resolve_url(page_url, src))
        });

    let synopsis = Selector::parse("div.sinopc")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .filter(|s| !s.is_empty());

    let mut scraped_info = HashMap::new();
    if let Ok(sel) = Selector::parse("div.infozingle p span") {
        for span in document.select(&sel) {
            let txt = clean_text(span);
            if let Some((k, v)) = txt.split_once(':') {
                let key = k.trim().to_string();
                let val = v.trim().to_string();
                if !key.is_empty() && !val.is_empty() {
                    scraped_info.insert(key, val);
                }
            }
        }
    }

    let mut episodes = Vec::new();
    if let (Ok(li_sel), Ok(a_sel), Ok(date_sel)) = (
        Selector::parse("div.episodelist ul li"),
        Selector::parse("a[href*='/episode/']"),
        Selector::parse("span.zeebr"),
    ) {
        for li in document.select(&li_sel) {
            let Some(a) = li.select(&a_sel).next() else {
                continue;
            };
            let Some(href) = a.value().attr("href") else {
                continue;
            };
            let ep_url = resolve_url(page_url, href);
            let title = clean_text(a);
            let released_at = li
                .select(&date_sel)
                .next()
                .map(clean_text)
                .filter(|s| !s.is_empty());
            episodes.push(EpisodeEntry {
                episode_id: stable_media_id("ep", &ep_url),
                title,
                page_url: ep_url,
                released_at,
            });
        }
    }

    MediaDetailResponse {
        media_id: stable_media_id(source_id, page_url),
        source_id: source_id.to_string(),
        category: "anime".to_string(),
        raw_title,
        page_url: page_url.to_string(),
        poster_url,
        synopsis,
        scraped_info,
        metadata: None,
        episodes,
        batch_packages: Vec::new(),
    }
}

/// Parses an Otakudesu episode page (`/episode/{slug}/`) for default embed, mirrors, and downloads.
pub fn parse_episode_streams(
    html: &str,
    page_url: &str,
    user_agent: &str,
) -> EpisodeStreamInfo {
    let document = Html::parse_document(html);

    let title = Selector::parse("h1.posttl")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .unwrap_or_default();

    let default_embed_url = Selector::parse("#embed_holder iframe")
        .ok()
        .and_then(|sel| {
            document
                .select(&sel)
                .next()
                .and_then(|el| el.value().attr("src"))
                .map(|src| resolve_url(page_url, src))
        });

    let mut mirrors = Vec::new();
    for (quality, class_name) in [("360p", "m360p"), ("480p", "m480p"), ("720p", "m720p")] {
        let sel_str = format!("div.mirrorstream ul.{class_name} li a");
        if let Some(sel) = Selector::parse(&sel_str).ok() {
            for a in document.select(&sel) {
                if let Some(data_content) = a.value().attr("data-content") {
                    let server_name = clean_text(a);
                    let is_default = a
                        .value()
                        .attr("data-default")
                        .map(|v| v.eq_ignore_ascii_case("true"))
                        .unwrap_or(false);
                    mirrors.push(MirrorStreamOption {
                        quality: quality.to_string(),
                        server_name,
                        data_content: data_content.to_string(),
                        is_default,
                    });
                }
            }
        }
    }

    let mut download_groups = Vec::new();
    if let (Ok(li_sel), Ok(strong_sel), Ok(a_sel)) = (
        Selector::parse("div.download ul li"),
        Selector::parse("strong"),
        Selector::parse("a[href]"),
    ) {
        for li in document.select(&li_sel) {
            let quality = li
                .select(&strong_sel)
                .next()
                .map(clean_text)
                .unwrap_or_else(|| "Unknown".to_string());
            let links: Vec<DownloadMirrorLink> = li
                .select(&a_sel)
                .filter_map(|a| {
                    let href = a.value().attr("href")?;
                    Some(DownloadMirrorLink {
                        host: clean_text(a),
                        url: resolve_url(page_url, href),
                    })
                })
                .collect();
            if !links.is_empty() {
                download_groups.push(BatchQualityGroup { quality, links });
            }
        }
    }

    let direct_streams = extract_streams_from_html(html, page_url, user_agent);

    EpisodeStreamInfo {
        title,
        default_embed_url,
        direct_streams,
        mirrors,
        download_groups,
    }
}

/// Resolves an Otakudesu mirror `data-content` payload via WordPress `admin-ajax.php`.
pub async fn resolve_mirror_ajax(
    client: &reqwest::Client,
    base_url: &str,
    data_content: &str,
) -> Result<Option<String>, CoreError> {
    let decoded_bytes = decode_base64(data_content).ok_or_else(|| CoreError::Parse {
        msg: "Invalid base64 in Otakudesu data-content".to_string(),
    })?;
    let payload_val: serde_json::Value = serde_json::from_slice(&decoded_bytes)?;
    let ajax_url = format!("{}/wp-admin/admin-ajax.php", base_url.trim_end_matches('/'));

    // Step 1: request nonce
    let nonce_resp: AjaxStringResponse = client
        .post(&ajax_url)
        .form(&[("action", OTAKUDESU_NONCE_ACTION)])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let nonce = nonce_resp.data.ok_or_else(|| CoreError::Parse {
        msg: "Missing nonce from Otakudesu admin-ajax.php".to_string(),
    })?;

    // Step 2: request base64-encoded iframe HTML
    let id_str = payload_val
        .get("id")
        .map(|v| v.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    let i_str = payload_val
        .get("i")
        .map(|v| v.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    let q_str = payload_val
        .get("q")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    let embed_resp: AjaxStringResponse = client
        .post(&ajax_url)
        .form(&[
            ("id", id_str.as_str()),
            ("i", i_str.as_str()),
            ("q", q_str.as_str()),
            ("nonce", nonce.as_str()),
            ("action", OTAKUDESU_MIRROR_ACTION),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let Some(b64_html) = embed_resp.data else {
        return Ok(None);
    };
    let html_bytes = decode_base64(&b64_html).ok_or_else(|| CoreError::Parse {
        msg: "Invalid base64 HTML returned from Otakudesu mirror AJAX".to_string(),
    })?;
    let iframe_html = String::from_utf8_lossy(&html_bytes);
    let doc = Html::parse_fragment(&iframe_html);
    let src = Selector::parse("iframe[src]")
        .ok()
        .and_then(|sel| {
            doc.select(&sel)
                .next()
                .and_then(|el| el.value().attr("src"))
                .map(|s| s.to_string())
        });
    Ok(src)
}

fn clean_text(el: scraper::ElementRef<'_>) -> String {
    el.text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn resolve_url(base: &str, relative: &str) -> String {
    if let Ok(b) = Url::parse(base) {
        if let Ok(j) = b.join(relative.trim()) {
            return j.to_string();
        }
    }
    relative.trim().to_string()
}

fn extract_last_slug(url: &str) -> String {
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Minimal standard Base64 decoder (avoids adding an extra crate to `core-rust`).
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}
