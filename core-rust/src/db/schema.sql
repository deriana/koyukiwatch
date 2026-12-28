PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS profiles (
    profile_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    avatar_color TEXT,
    pin_hash TEXT,
    is_kids INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS scraping_sources (
    source_id TEXT PRIMARY KEY,
    category TEXT NOT NULL, -- 'movie' | 'anime' | 'music'
    base_url TEXT NOT NULL,
    search_path_template TEXT NOT NULL,
    item_selector TEXT,
    title_selector TEXT,
    link_selector TEXT,
    poster_selector TEXT,
    is_enabled INTEGER NOT NULL DEFAULT 1,
    last_checked_at INTEGER
);

CREATE TABLE IF NOT EXISTS metadata_cache (
    cache_key TEXT PRIMARY KEY, -- format: "{category}:{normalized_clean_title}"
    provider TEXT NOT NULL,     -- 'tmdb' | 'jikan' | 'anilist' | 'tvmaze' | 'imdb_public'
    external_id TEXT,           -- imdb_id / tmdb_id / mal_id
    clean_title TEXT NOT NULL,
    overview TEXT,
    poster_url TEXT,
    rating REAL,
    release_year INTEGER,
    raw_json TEXT,
    expires_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS watch_history (
    profile_id TEXT NOT NULL DEFAULT 'default',
    media_id TEXT NOT NULL,
    episode_id TEXT NOT NULL,
    last_position_ms INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    media_type TEXT NOT NULL DEFAULT 'anime',
    source_id TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL DEFAULT '',
    thumbnail_url TEXT,
    page_url TEXT NOT NULL DEFAULT '',
    play_count INTEGER NOT NULL DEFAULT 1,
    is_completed INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (profile_id, media_id, episode_id)
);

CREATE TABLE IF NOT EXISTS downloads (
    download_id TEXT PRIMARY KEY,
    media_id TEXT NOT NULL,
    episode_id TEXT NOT NULL,
    local_path TEXT NOT NULL,
    file_size_bytes INTEGER NOT NULL DEFAULT 0,
    downloaded_bytes INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL, -- 'queued' | 'downloading' | 'completed' | 'failed'
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_downloads_media_ep ON downloads(media_id, episode_id);

CREATE TABLE IF NOT EXISTS subtitles (
    sub_id TEXT PRIMARY KEY,
    media_id TEXT NOT NULL,
    episode_id TEXT NOT NULL,
    language TEXT NOT NULL,
    local_path TEXT NOT NULL,
    format TEXT NOT NULL, -- 'srt' | 'vtt'
    is_managed_file INTEGER NOT NULL DEFAULT 0 -- 1 if downloaded by engine (deleted on clean delete)
);

CREATE INDEX IF NOT EXISTS idx_subtitles_media_ep ON subtitles(media_id, episode_id);

CREATE TABLE IF NOT EXISTS collections (
    collection_id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL DEFAULT 'default',
    name TEXT NOT NULL,
    description TEXT,
    kind TEXT NOT NULL DEFAULT 'mixed', -- 'mixed' | 'music' | 'anime' | 'film'
    cover_url TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS collection_items (
    collection_id TEXT NOT NULL,
    media_id TEXT NOT NULL,
    media_type TEXT NOT NULL, -- 'anime' | 'movie' | 'series' | 'music'
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    subtitle TEXT,
    thumbnail_url TEXT,
    page_url TEXT NOT NULL,
    stream_hint TEXT,
    position INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (collection_id, media_id),
    FOREIGN KEY (collection_id) REFERENCES collections(collection_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_collection_items_order
    ON collection_items(collection_id, position ASC);

CREATE TABLE IF NOT EXISTS library_items (
    profile_id TEXT NOT NULL DEFAULT 'default',
    media_id TEXT NOT NULL,
    media_type TEXT NOT NULL, -- 'anime' | 'movie' | 'series' | 'music'
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    subtitle TEXT,
    thumbnail_url TEXT,
    page_url TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'planned', -- 'none' | 'planned' | 'active' | 'completed' | 'on_hold' | 'dropped'
    is_favorite INTEGER NOT NULL DEFAULT 0,
    user_rating REAL,
    notes TEXT,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (profile_id, media_id)
);

CREATE INDEX IF NOT EXISTS idx_library_type_status
    ON library_items(profile_id, media_type, status, is_favorite);

CREATE TABLE IF NOT EXISTS play_queue (
    queue_id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL DEFAULT 'default',
    media_id TEXT NOT NULL,
    episode_id TEXT NOT NULL DEFAULT '',
    media_type TEXT NOT NULL,
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    subtitle TEXT,
    thumbnail_url TEXT,
    page_url TEXT NOT NULL,
    stream_hint TEXT,
    position INTEGER NOT NULL,
    added_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_play_queue_pos ON play_queue(profile_id, position ASC);

CREATE TABLE IF NOT EXISTS search_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id TEXT NOT NULL DEFAULT 'default',
    query TEXT NOT NULL,
    scope TEXT NOT NULL DEFAULT 'all', -- 'all' | 'anime' | 'film' | 'music'
    searched_at INTEGER NOT NULL,
    UNIQUE(profile_id, query, scope)
);

CREATE INDEX IF NOT EXISTS idx_search_history_time ON search_history(profile_id, searched_at DESC);

CREATE TABLE IF NOT EXISTS lyrics_cache (
    cache_key TEXT PRIMARY KEY,
    track_name TEXT NOT NULL,
    artist_name TEXT NOT NULL,
    album_name TEXT,
    duration_secs REAL,
    plain_lyrics TEXT,
    synced_lyrics TEXT,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS local_folders (
    folder_id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL DEFAULT 'default',
    path TEXT NOT NULL,
    media_type TEXT NOT NULL DEFAULT 'auto', -- 'auto' | 'movie' | 'series' | 'anime' | 'music'
    recursive INTEGER NOT NULL DEFAULT 1,
    last_scanned_at INTEGER,
    UNIQUE(profile_id, path)
);

CREATE TABLE IF NOT EXISTS local_media (
    local_id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL DEFAULT 'default',
    file_path TEXT NOT NULL,
    file_name TEXT NOT NULL,
    file_size_bytes INTEGER NOT NULL DEFAULT 0,
    extension TEXT NOT NULL,
    media_type TEXT NOT NULL, -- 'movie' | 'series' | 'anime' | 'music'
    title TEXT NOT NULL,
    clean_title TEXT NOT NULL,
    artist TEXT,
    album TEXT,
    episode_label TEXT,
    overview TEXT,
    poster_url TEXT,
    backdrop_url TEXT,
    rating REAL,
    release_year INTEGER,
    external_id TEXT,
    metadata_provider TEXT,
    subtitle_path TEXT,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE(profile_id, file_path)
);

CREATE INDEX IF NOT EXISTS idx_local_media_profile_type
    ON local_media(profile_id, media_type, updated_at DESC);
