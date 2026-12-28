use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::models::ScrapingSource;

/// Returns the initial seed list of scraping sources from PRD Section 5.
pub fn default_sources() -> Vec<ScrapingSource> {
    vec![
        ScrapingSource {
            source_id: "example_ref".to_string(),
            category: "movie".to_string(),
            base_url: "https://example-catalog.test".to_string(),
            search_path_template: "/?s={query}".to_string(),
            item_selector: Some("article.post".to_string()),
            title_selector: Some("h2.title".to_string()),
            link_selector: Some("a.thumb".to_string()),
            poster_selector: None,
            is_enabled: false,
        },
        ScrapingSource {
            source_id: "src_film_01".to_string(),
            category: "movie".to_string(),
            base_url: "https://z4.idlixku.com".to_string(),
            search_path_template: "/?s={query}".to_string(),
            item_selector: None,
            title_selector: None,
            link_selector: None,
            poster_selector: None,
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_film_02".to_string(),
            category: "movie".to_string(),
            base_url: String::new(),
            search_path_template: "/search/{query}".to_string(),
            item_selector: None,
            title_selector: None,
            link_selector: None,
            poster_selector: None,
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_anime_01".to_string(),
            category: "anime".to_string(),
            base_url: "https://otakudesu.host".to_string(),
            search_path_template: "/?s={query}".to_string(),
            item_selector: None,
            title_selector: None,
            link_selector: None,
            poster_selector: None,
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_anime_02".to_string(),
            category: "anime".to_string(),
            base_url: "https://alqanime.net".to_string(),
            search_path_template: "/search?q={query}".to_string(),
            item_selector: None,
            title_selector: None,
            link_selector: None,
            poster_selector: None,
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_music_01".to_string(),
            category: "music".to_string(),
            base_url: String::new(),
            search_path_template: "/api/search?q={query}".to_string(),
            item_selector: None,
            title_selector: None,
            link_selector: None,
            poster_selector: None,
            is_enabled: true,
        },
    ]
}

/// Seeds initial settings and scraping sources without overwriting existing user data.
pub fn seed_defaults(db: &Database) -> Result<(), CoreError> {
    let now = now_unix_secs();
    db.with_conn_mut(|conn| {
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
            rusqlite::params!["remote_config_version", "0", now],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
            rusqlite::params!["auto_save_redirect", "true", now],
        )?;

        for src in default_sources() {
            tx.execute(
                "INSERT OR IGNORE INTO scraping_sources (
                    source_id, category, base_url, search_path_template,
                    item_selector, title_selector, link_selector, poster_selector, is_enabled
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    src.source_id,
                    src.category,
                    src.base_url,
                    src.search_path_template,
                    src.item_selector,
                    src.title_selector,
                    src.link_selector,
                    src.poster_selector,
                    if src.is_enabled { 1 } else { 0 },
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
}
