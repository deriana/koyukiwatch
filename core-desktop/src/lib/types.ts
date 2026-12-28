// Cerminan struct DTO di core-rust/src/models.rs. Ubah di sini hanya jika models.rs berubah.

export type MediaType = 'anime' | 'movie' | 'series' | 'music' | 'local'
export type LibraryStatus = 'none' | 'planned' | 'active' | 'completed' | 'on_hold' | 'dropped'
export type CollectionKind = 'mixed' | 'music' | 'anime' | 'film'

export interface ScrapingSource {
  source_id: string
  category: string
  base_url: string
  search_path_template: string
  is_enabled: boolean
}

export interface SourcePingResult {
  source_id: string
  category: string
  base_url: string
  final_url: string | null
  is_enabled: boolean
  reachable: boolean
  redirected: boolean
  http_status: number | null
  latency_ms: number
  error: string | null
}

export interface MediaItem {
  media_id: string
  source_id: string
  raw_title: string
  page_url: string
  thumbnail_url: string | null
  category: string
}

export interface HomeCardItem extends MediaItem {
  badge: string | null
  subtitle_meta: string | null
}

export interface HeroItem {
  media_id: string
  source_id: string
  category: string
  title: string
  overview: string | null
  poster_url: string | null
  backdrop_url: string | null
  rating: number | null
  release_year: number | null
  page_url: string
}

export interface HomeRow {
  row_id: string
  title: string
  kind: 'local_history' | 'local_downloads' | 'remote_carousel'
  source_id: string | null
  more_endpoint: string | null
  items: HomeCardItem[]
}

export interface HomeFeed {
  hero: HeroItem[]
  rows: HomeRow[]
}

export interface ScheduleDay {
  day: string
  items: { media_id: string; source_id: string; title: string; page_url: string }[]
}

export interface GenreItem {
  slug: string
  name: string
  source_id: string
  category: string
  url: string
}

export interface SeasonItem {
  slug: string
  name: string
  url: string
}

export interface EpisodeEntry {
  episode_id: string
  title: string
  page_url: string
  released_at: string | null
}

export interface BatchQualityGroup {
  quality: string
  links: { host: string; url: string }[]
}

export interface BatchPackage {
  title: string
  qualities: BatchQualityGroup[]
}

export interface StreamSource {
  stream_url: string
  quality: string
  is_hls: boolean
  headers: Record<string, string>
  subtitles: { url: string; language: string; format: string }[]
}

export interface MirrorStreamOption {
  quality: string
  server_name: string
  data_content: string
  is_default: boolean
}

export interface EpisodeStreamInfo {
  title: string
  default_embed_url: string | null
  direct_streams: StreamSource[]
  mirrors: MirrorStreamOption[]
  download_groups: BatchQualityGroup[]
}

export interface CreditPerson {
  role_type: string
  name: string
  character: string | null
  avatar_url: string | null
}

export interface MetadataDetail {
  provider: string
  clean_title: string
  overview: string | null
  poster_url: string | null
  backdrop_url: string | null
  rating: number | null
  release_year: number | null
  genres: string[]
  studios: string[]
  trailer_youtube_id: string | null
  credits: CreditPerson[]
}

export interface MediaDetailResponse {
  media_id: string
  source_id: string
  category: string
  raw_title: string
  page_url: string
  poster_url: string | null
  synopsis: string | null
  scraped_info: Record<string, string>
  metadata: MetadataDetail | null
  episodes: EpisodeEntry[]
  batch_packages: BatchPackage[]
}

export interface PlaybackTarget {
  is_local: boolean
  uri: string
  headers: Record<string, string>
  subtitles: { sub_id: string; language: string; local_path: string; format: string }[]
  resume_position_ms: number
}

export interface DownloadJob {
  download_id: string
  media_id: string
  episode_id: string
  local_path: string
  file_size_bytes: number
  downloaded_bytes: number
  status: string
}

export interface WatchHistoryItem {
  media_id: string
  episode_id: string
  last_position_ms: number
  duration_ms: number
  updated_at: number
  media_type: MediaType
  source_id: string
  title: string
  thumbnail_url: string | null
  page_url: string
  play_count: number
  is_completed: boolean
}

export interface SaveWatchHistoryInput {
  media_id: string
  episode_id: string
  position_ms: number
  duration_ms: number
  media_type?: MediaType
  source_id?: string
  title?: string
  thumbnail_url?: string | null
  page_url?: string
}

export interface MusicTrack {
  track_id: string
  source: string
  title: string
  artist: string
  album: string | null
  duration_ms: number
  thumbnail_url: string | null
  page_url: string
  stream_hint: string | null
  play_count: string | null
}

export interface MusicStreamResult {
  track_id: string
  source: string
  stream_url: string | null
  is_hls: boolean
  embed_url: string | null
}

export interface LyricLine {
  time_ms: number
  text: string
}

export interface LyricsResult {
  track_name: string
  artist_name: string
  instrumental: boolean
  plain_lyrics: string | null
  synced_lines: LyricLine[]
}

export interface ArtistDetail {
  artist_id: string
  name: string
  picture_url: string | null
  bio: string | null
  fans_count: number
  albums_count: number
  top_tracks: {
    track_id: string
    title: string
    duration_secs: number
    preview_url: string | null
    album_title: string | null
    cover_url: string | null
  }[]
  albums: {
    album_id: string
    title: string
    cover_url: string | null
    release_date: string | null
    record_type: string | null
  }[]
}

export interface MusicHomeFeed {
  shelves: { shelf_id: string; title: string; source: string; items: MusicTrack[] }[]
}

export interface CollectionSummary {
  collection_id: string
  name: string
  description: string | null
  kind: CollectionKind
  cover_url: string | null
  item_count: number
}

/** Bentuk item yang diterima koleksi, daftar, dan antrean. */
export interface SavableItem {
  media_id: string
  media_type: MediaType
  source_id: string
  title: string
  subtitle?: string | null
  thumbnail_url?: string | null
  page_url: string
  stream_hint?: string | null
}

export interface CollectionItemEntry extends SavableItem {
  collection_id: string
  position: number
}

export interface LibraryItem extends SavableItem {
  status: LibraryStatus
  is_favorite: boolean
  user_rating: number | null
  notes: string | null
}

export type UpsertLibraryInput = Omit<SavableItem, 'stream_hint'> & {
  status?: LibraryStatus
  is_favorite?: boolean
  user_rating?: number | null
  notes?: string | null
}

export interface QueueItem extends SavableItem {
  queue_id: string
  episode_id: string
  position: number
}

export type QueueItemInput = SavableItem & { episode_id?: string }
export type QueueMode = 'append' | 'play_next' | 'replace'

export interface SearchHistoryEntry {
  id: number
  query: string
  scope: string
}

export interface StorageSummary {
  downloads_bytes: number
  downloads_count: number
  subtitles_bytes: number
  subtitles_count: number
  db_bytes: number
  metadata_cache_count: number
  lyrics_cache_count: number
  total_bytes: number
}

export interface BackupImportSummary {
  collections_imported: number
  collection_items_imported: number
  library_imported: number
  history_imported: number
  sources_imported: number
  settings_imported: number
}

export interface ProfileInfo {
  profile_id: string
  name: string
  avatar_color: string | null
  has_pin: boolean
  is_kids: boolean
  is_active: boolean
}

export interface LocalMediaFolder {
  folder_id: string
  path: string
  media_type: string
  recursive: boolean
  last_scanned_at: number | null
}

export interface LocalMediaItem {
  local_id: string
  file_path: string
  file_name: string
  file_size_bytes: number
  extension: string
  media_type: MediaType
  title: string
  clean_title: string
  artist: string | null
  album: string | null
  episode_label: string | null
  overview: string | null
  poster_url: string | null
  backdrop_url: string | null
  rating: number | null
  release_year: number | null
  metadata_provider: string | null
  subtitle_path: string | null
}

export type UpdateLocalMediaInput = Partial<{
  title: string
  media_type: string
  artist: string
  album: string
  episode_label: string
  overview: string
  poster_url: string
  release_year: number
  subtitle_path: string
}>

export interface LocalScanSummary {
  scanned_files: number
  added_or_updated: number
  matched_metadata: number
  pruned_missing: number
}
