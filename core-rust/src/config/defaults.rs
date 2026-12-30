use crate::db::{now_unix_secs, Database};
use crate::error::CoreError;
use crate::models::ScrapingSource;

/// Returns the initial seed list of scraping sources updated with verified selectors from `scraping-specs/`.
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
            search_path_template: "/search?q={query}".to_string(),
            item_selector: Some("section.sr-only[aria-label='IDLIX content catalog'] li".to_string()),
            title_selector: Some("a".to_string()),
            link_selector: Some("a".to_string()),
            poster_selector: None,
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_film_02".to_string(),
            category: "movie".to_string(),
            base_url: "https://tv2.layarkaca21.dad".to_string(),
            search_path_template: "/?s={query}".to_string(),
            item_selector: Some("article.item-infinite".to_string()),
            title_selector: Some("h2.entry-title a".to_string()),
            link_selector: Some("h2.entry-title a".to_string()),
            poster_selector: Some("div.content-thumbnail img".to_string()),
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_anime_01".to_string(),
            category: "anime".to_string(),
            base_url: "https://otakudesu.host".to_string(),
            search_path_template: "/?s={query}&post_type=anime".to_string(),
            item_selector: Some("ul.chivsrc > li".to_string()),
            title_selector: Some("h2 a".to_string()),
            link_selector: Some("h2 a".to_string()),
            poster_selector: Some("img".to_string()),
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_anime_02".to_string(),
            category: "anime".to_string(),
            base_url: "https://kusonime.com".to_string(),
            search_path_template: "/?s={query}&post_type=post".to_string(),
            item_selector: Some("div.kover".to_string()),
            title_selector: Some("h2.episodeye a".to_string()),
            link_selector: Some("h2.episodeye a".to_string()),
            poster_selector: Some("div.thumbz img".to_string()),
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_music_01".to_string(),
            category: "music".to_string(),
            base_url: "https://music.youtube.com".to_string(),
            search_path_template: "/search?q={query}".to_string(),
            item_selector: None,
            title_selector: None,
            link_selector: None,
            poster_selector: None,
            is_enabled: true,
        },
        ScrapingSource {
            source_id: "src_music_02".to_string(),
            category: "music".to_string(),
            base_url: "https://soundcloud.com".to_string(),
            search_path_template: "/search/sounds?q={query}".to_string(),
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

        // One-time migration to activate IDLIX (`src_film_01`) on existing databases that seeded it as disabled.
        let idlix_migrated: i64 = tx.query_row(
            "SELECT COUNT(*) FROM settings WHERE key = 'seed_enable_idlix_v1'",
            [],
            |row| row.get(0),
        )?;
        if idlix_migrated == 0 {
            tx.execute(
                "UPDATE scraping_sources
                 SET is_enabled = 1,
                     base_url = CASE
                         WHEN trim(base_url) = '' THEN 'https://z4.idlixku.com'
                         ELSE base_url
                     END
                 WHERE source_id = 'src_film_01'",
                [],
            )?;
            tx.execute(
                "INSERT INTO settings (key, value, updated_at) VALUES ('seed_enable_idlix_v1', '1', ?1)",
                rusqlite::params![now],
            )?;
        }

        tx.commit()?;
        Ok(())
    })
}
