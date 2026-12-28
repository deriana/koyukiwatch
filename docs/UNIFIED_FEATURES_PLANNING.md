# Unified Cross-Module Features Planning — `core-rust` & `core-http`

> **Versi**: v1.0.0 — Feature & Schema Blueprint (Belum Implementasi Kode)  
> **Tanggal**: 28 Desember 2026  
> **Prinsip Utama**: **Polymorphic Unified Domain (1 Fitur, 0 Duplikasi)** — Seluruh fitur perpustakaan, playlist, history, antrean, pencarian, penyimpanan offline, dan backup dibangun **satu kali** dan berlaku seragam untuk **Anime**, **Film & Series**, dan **Music** melalui discriminator `media_type` (`"anime" | "movie" | "series" | "music"`).

---

## 1. Daftar Lengkap Fitur Unified (Lintas Modul)

| No | Fitur | Fungsi di **Music** | Fungsi di **Film & Series** | Fungsi di **Anime** |
| :-: | :--- | :--- | :--- | :--- |
| 1 | **Unified Collections / Playlists** | Playlist lagu custom (*Lagu Coding*, *Chill*), urut manual, shuffle | Watchlist / Maraton (*Marvel Marathon*, *Weekend*) | Custom Anime List (*Favorit*, *Tonton Ulang*, atau mix Anime + OST) |
| 2 | **Unified Library & Favorites** | Liked Songs (❤️), rating pribadi, catatan | Watchlist (`planned`), `watching`, `completed`, ❤️, rating 1–10 | Anime status tracking (`watching`/`planned`/`completed`/`on_hold`/`dropped`), ❤️, rating |
| 3 | **Unified Playback History *(Upgrade)*** | **Recently Played** & **Most Played** (`play_count`) | **Continue Watching** (menit terakhir + poster/judul) | **Continue Watching** (episode + menit terakhir + auto-mark selesai ≥ 90%) |
| 4 | **Unified Playback Queue (`Up Next`)** | Play Next, Add to Queue, Shuffle, Repeat One/All | Antrean maraton film dari Collection | Auto-play Next Episode ala Netflix |
| 5 | **Unified Search History** | Riwayat pencarian lagu/artis | Riwayat pencarian film/series | Riwayat pencarian anime (penting untuk remote D-Pad Smart TV) |
| 6 | **Offline Storage, Lyrics Cache & Cleaner** | Cache lirik sinkron (`.lrc`) offline + penggunaan disk audio | Pemakaian disk video + subtitle + hapus cache expired | Pemakaian disk episode/batch + subtitle + cancel/clean |
| 7 | **Local Backup (Export / Import JSON)** | Ekspor/impor playlist & liked songs antar perangkat | Ekspor/impor watchlist, rating & history antar PC ↔ Smart TV | Ekspor/impor anime list, custom URL sumber & settings |
| 8 | *(Opsional)* **Multi-Profile Lokal** | Pisah playlist/history per profil | Pisah watchlist & history TV keluarga vs pribadi | Pisah progress episode antar anggota keluarga |

---

## 2. Rancangan Skema SQLite (Backward-Compatible)

Semua tabel baru ditambahkan ke `src/db/schema.sql`, sedangkan upgrade `watch_history` dijalankan via migrasi aman (`ALTER TABLE ... ADD COLUMN` hanya bila kolom belum ada) agar database lama tetap utuh.

```sql
-- 1. Unified Collections / Playlists
CREATE TABLE IF NOT EXISTS collections (
    collection_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT,
    -- 'mixed' | 'music' | 'anime' | 'film'
    kind TEXT NOT NULL DEFAULT 'mixed',
    cover_url TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS collection_items (
    collection_id TEXT NOT NULL,
    media_id TEXT NOT NULL,
    -- 'anime' | 'movie' | 'series' | 'music'
    media_type TEXT NOT NULL,
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    subtitle TEXT,            -- nama artis / info episode / tahun
    thumbnail_url TEXT,
    page_url TEXT NOT NULL,
    stream_hint TEXT,         -- opsional: SoundCloud transcoding / YTM videoId
    position INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (collection_id, media_id),
    FOREIGN KEY (collection_id) REFERENCES collections(collection_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_collection_items_order
    ON collection_items(collection_id, position ASC);

-- 2. Unified Library & Favorites
CREATE TABLE IF NOT EXISTS library_items (
    media_id TEXT PRIMARY KEY,
    media_type TEXT NOT NULL, -- 'anime' | 'movie' | 'series' | 'music'
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    subtitle TEXT,
    thumbnail_url TEXT,
    page_url TEXT NOT NULL,
    -- 'none' | 'planned' | 'active' | 'completed' | 'on_hold' | 'dropped'
    status TEXT NOT NULL DEFAULT 'planned',
    is_favorite INTEGER NOT NULL DEFAULT 0,
    user_rating REAL,         -- opsional 1.0 - 10.0
    notes TEXT,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_library_type_status
    ON library_items(media_type, status, is_favorite);

-- 3. Upgrade watch_history (Safe Migration Columns)
-- Kolom baru pada tabel watch_history yang sudah ada:
--   media_type    TEXT NOT NULL DEFAULT 'anime'
--   source_id     TEXT NOT NULL DEFAULT ''
--   title         TEXT NOT NULL DEFAULT ''
--   thumbnail_url TEXT
--   page_url      TEXT NOT NULL DEFAULT ''
--   play_count    INTEGER NOT NULL DEFAULT 1
--   is_completed  INTEGER NOT NULL DEFAULT 0

-- 4. Unified Playback Queue ("Up Next")
CREATE TABLE IF NOT EXISTS play_queue (
    queue_id TEXT PRIMARY KEY,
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

CREATE INDEX IF NOT EXISTS idx_play_queue_pos ON play_queue(position ASC);

-- 5. Unified Search History
CREATE TABLE IF NOT EXISTS search_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    query TEXT NOT NULL,
    -- 'all' | 'anime' | 'film' | 'music'
    scope TEXT NOT NULL DEFAULT 'all',
    searched_at INTEGER NOT NULL,
    UNIQUE(query, scope)
);

-- 6. Offline Synced Lyrics Cache (untuk pemutaran musik offline)
CREATE TABLE IF NOT EXISTS lyrics_cache (
    cache_key TEXT PRIMARY KEY, -- "{normalized_artist}:{normalized_track}"
    track_name TEXT NOT NULL,
    artist_name TEXT NOT NULL,
    album_name TEXT,
    duration_secs REAL,
    plain_lyrics TEXT,
    synced_lyrics TEXT,
    updated_at INTEGER NOT NULL
);
```

---

## 3. Kontrak API Unified (`/api/v1/local/...` & `CoreEngine`)

Seluruh fitur dikelompokkan bersih di bawah modul `/api/v1/local/...` (dan tersedia langsung sebagai method pada `CoreEngine` untuk Tauri & Android Smart TV UniFFI):

### A. Collections / Playlists
| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/local/collections` | `kind?` | Daftar semua playlist/collection beserta jumlah item |
| `POST` | `/api/v1/local/collections` | `{ name, description?, kind?, cover_url? }` | Buat collection/playlist baru |
| `PATCH` | `/api/v1/local/collections/{id}` | `{ name?, description?, cover_url? }` | Rename / edit info collection |
| `DELETE` | `/api/v1/local/collections/{id}` | — | Hapus collection (cascade items) |
| `GET` | `/api/v1/local/collections/{id}/items` | `media_type?` | Ambil isi collection (urut `position ASC`) |
| `POST` | `/api/v1/local/collections/{id}/items` | `{ media_id, media_type, source_id, title, subtitle?, thumbnail_url?, page_url, stream_hint? }` | Tambah lagu/film/anime ke collection |
| `DELETE` | `/api/v1/local/collections/{id}/items/{media_id}` | — | Hapus 1 item dari collection |
| `PUT` | `/api/v1/local/collections/{id}/reorder` | `{ media_ids: [...] }` | Atur ulang urutan item (drag & drop) |

### B. Library & Favorites
| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/local/library` | `media_type?`, `status?`, `favorite_only?` | List perpustakaan terpadu lintas modul |
| `PUT` | `/api/v1/local/library` | `{ media_id, media_type, source_id, title, subtitle?, thumbnail_url?, page_url, status?, is_favorite?, user_rating?, notes? }` | Simpan/update status, favorit ❤️, atau rating |
| `POST` | `/api/v1/local/library/{media_id}/favorite` | `{ is_favorite }` | Toggle cepat tombol ❤️ |
| `DELETE` | `/api/v1/local/library/{media_id}` | — | Hapus dari library |

### C. Unified Playback History *(Upgrade)*
| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/local/watch-history` | `media_type?`, `sort=recent\|most_played`, `limit=20` | Continue Watching / Recently Played / Most Played |
| `PUT` | `/api/v1/local/watch-history` | `{ media_id, episode_id, position_ms, duration_ms, media_type?, source_id?, title?, thumbnail_url?, page_url? }` | Simpan progress & increment `play_count` + auto `is_completed` (≥ 90%) |
| `DELETE` | `/api/v1/local/watch-history/{media_id}/{episode_id}` | — | Hapus 1 entri history |
| `DELETE` | `/api/v1/local/watch-history` | `media_type?` | Bersihkan semua history (atau khusus 1 kategori) |

### D. Playback Queue (`Up Next`)
| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/local/queue` | — | Ambil antrean pemutaran aktif |
| `POST` | `/api/v1/local/queue` | `{ items: [...], mode: "append" \| "play_next" \| "replace" }` | Tambah ke antrean / Play Next / ganti antrean dari Playlist |
| `DELETE` | `/api/v1/local/queue/{queue_id}` | — | Hapus 1 item dari antrean |
| `DELETE` | `/api/v1/local/queue` | — | Kosongkan antrean |

### E. Search History
| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/local/search-history` | `scope?`, `limit=15` | Riwayat pencarian terakhir |
| `POST` | `/api/v1/local/search-history` | `{ query, scope? }` | Catat kata kunci (otomatis juga bisa dicatat saat `/search`) |
| `DELETE` | `/api/v1/local/search-history` | `query?`, `scope?` | Hapus 1 item atau bersihkan semua riwayat |

### F. Offline Storage, Lyrics Cache & Backup Export/Import
| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/local/storage` | — | Ringkasan pemakaian disk (`downloads_bytes`, `subtitles_bytes`, `db_bytes`, jumlah file per kategori) |
| `POST` | `/api/v1/local/storage/clean-cache` | — | Hapus `metadata_cache` yang kedaluwarsa & jalankan SQLite `VACUUM` |
| `GET` | `/api/v1/local/backup/export` | — | Export seluruh `collections`, `library`, `watch_history`, `sources`, dan `settings` non-sensitif ke 1 JSON |
| `POST` | `/api/v1/local/backup/import` | `{ backup_json, merge: true\|false }` | Import/restore backup JSON antar perangkat (PC ↔ Smart TV) secara transaksional |

---

## 4. Urutan Eksekusi & Verifikasi (Saat Disetujui)

1. **Tahap 1 — SQLite Schema & Safe Migrations (`src/db/`)**: Tambah tabel `collections`, `collection_items`, `library_items`, `play_queue`, `search_history`, `lyrics_cache`, serta migrasi kolom aman pada `watch_history`.
2. **Tahap 2 — Unified Local Module (`src/library/`)**: Implementasi penuh CRUD Collections, Library/Favorites, Upgraded History, Queue, Search History, Offline Lyrics Cache (auto-cache di `music::get_lyrics`), Storage Summary, dan Backup Export/Import + expose UniFFI di `CoreEngine`.
3. **Tahap 3 — REST API (`core-http/src/routes/local.rs`)**: Sambungkan semua endpoint `/api/v1/local/...` + update `GET /api/v1/home` agar `continue_watching` menampilkan `title` & `thumbnail_url` asli.
4. **Tahap 4 — Testing & Audit**: Integration tests (SQLite migration, cascade delete, reorder, backup round-trip, offline lyrics cache), `cargo clippy -- -D warnings`, `cargo build --release`, dan commit per tahap.
