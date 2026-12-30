import type * as T from './types'

export const API_BASE: string =
  import.meta.env.VITE_API_BASE ?? 'http://127.0.0.1:8787/api/v1'

export class ApiError extends Error {
  constructor(
    readonly code: string,
    message: string,
  ) {
    super(message)
  }
}

type Query = Record<string, string | number | boolean | null | undefined>

function url(path: string, query?: Query) {
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(query ?? {})) {
    if (value !== undefined && value !== null && value !== '') params.set(key, String(value))
  }
  const qs = params.toString()
  return `${API_BASE}${path}${qs ? `?${qs}` : ''}`
}

async function unwrap<R>(res: Response): Promise<R> {
  const body = await res.json().catch(() => null)
  if (body?.ok) return body.data as R
  throw new ApiError(
    body?.error?.code ?? 'UNKNOWN',
    body?.error?.message ?? `Engine menjawab dengan status ${res.status}`,
  )
}

async function request<R>(method: string, path: string, query?: Query, body?: unknown): Promise<R> {
  let res: Response
  try {
    res = await fetch(url(path, query), {
      method,
      headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new ApiError('ENGINE_OFFLINE', 'Engine lokal tidak bisa dihubungi.')
  }
  return unwrap<R>(res)
}

const get = <R>(path: string, query?: Query) => request<R>('GET', path, query)
const post = <R>(path: string, body?: unknown) => request<R>('POST', path, undefined, body)
const put = <R>(path: string, body: unknown) => request<R>('PUT', path, undefined, body)
const patch = <R>(path: string, body: unknown) => request<R>('PATCH', path, undefined, body)
const del = <R = unknown>(path: string, query?: Query) => request<R>('DELETE', path, query)
const seg = encodeURIComponent

/** Kategori yang ditangani modul /film; selain itu ditangani /anime. */
const moduleOf = (kind: string) => (kind === 'anime' ? 'anime' : 'film')

export const api = {
  health: () => get<{ status: string; version: string; sources_count: number }>('/system/health'),
  home: () => get<T.HomeFeed>('/home'),
  search: (q: string, category: string, page = 1, source_id?: string) =>
    get<T.MediaItem[]>('/search', {
      q,
      category,
      source_id: source_id && source_id !== 'all' ? source_id : undefined,
      page,
    }),

  anime: {
    home: (source_id?: string) =>
      get<T.HomeFeed>('/anime/home', {
        source_id: source_id && source_id !== 'all' ? source_id : undefined,
      }),
    schedule: () => get<{ days: T.ScheduleDay[] }>('/anime/schedule').then((r) => r.days),
    ongoing: (page: number) => get<T.HomeCardItem[]>('/anime/ongoing', { page }),
    complete: (page: number) => get<T.HomeCardItem[]>('/anime/complete', { page }),
    batch: (type: string, page: number) => get<T.HomeCardItem[]>('/anime/batch', { type, page }),
    seasons: () => get<T.SeasonItem[]>('/anime/seasons'),
    season: (slug: string, page: number) =>
      get<T.HomeCardItem[]>(`/anime/seasons/${seg(slug)}`, { page }),
    genres: () => get<T.GenreItem[]>('/anime/genres'),
    genre: (slug: string, source_id: string, page: number) =>
      get<T.HomeCardItem[]>(`/anime/genre/${seg(slug)}`, { source_id, page }),
  },

  film: {
    home: (source_id?: string) =>
      get<T.HomeFeed>('/film/home', {
        source_id: source_id && source_id !== 'all' ? source_id : undefined,
      }),
    movies: (page = 1, source_id?: string) =>
      get<T.HomeCardItem[]>('/film/movies', {
        page,
        source_id: source_id && source_id !== 'all' ? source_id : undefined,
      }),
    series: (page = 1, source_id?: string) =>
      get<T.HomeCardItem[]>('/film/series', {
        page,
        source_id: source_id && source_id !== 'all' ? source_id : undefined,
      }),
    genres: () => get<T.GenreItem[]>('/film/genres'),
    genre: (slug: string, source_id: string, page: number) =>
      get<T.HomeCardItem[]>(`/film/genre/${seg(slug)}`, { source_id, page }),
  },

  title: {
    detail: (kind: string, source_id: string, page_url: string) =>
      get<T.MediaDetailResponse>(`/${moduleOf(kind)}/detail`, { source_id, page_url, enrich: true }),
    streams: (kind: string, source_id: string, page_url: string) =>
      get<T.EpisodeStreamInfo>(`/${moduleOf(kind)}/streams`, { source_id, page_url }),
    mirror: (kind: string, source_id: string, data_content: string) =>
      get<{ embed_url: string | null }>(`/${moduleOf(kind)}/streams/resolve-mirror`, {
        source_id,
        data_content,
      }),
  },

  music: {
    home: (source?: string) =>
      get<T.MusicHomeFeed>('/music/home', {
        source: source && source !== 'all' ? source : undefined,
      }),
    search: (q: string, source = 'all', limit = 20) =>
      get<T.MusicTrack[]>('/music/search', { q, source, limit }),
    stream: (t: { source: string; id: string; hint?: string | null; title: string; artist: string }) =>
      get<T.MusicStreamResult>('/music/stream', {
        source: t.source,
        track_id: t.id,
        stream_hint: t.hint,
        title: t.title,
        artist: t.artist,
      }),
    lyrics: (track: string, artist: string, duration?: number) =>
      get<T.LyricsResult>('/music/lyrics', { track, artist, duration }),
    artist: (name: string) => get<T.ArtistDetail>('/music/artist', { name }),
  },

  collections: {
    list: () => get<T.CollectionSummary[]>('/local/collections'),
    create: (body: { name: string; description?: string; kind?: T.CollectionKind }) =>
      post<T.CollectionSummary>('/local/collections', body),
    update: (id: string, body: { name?: string; description?: string }) =>
      patch<T.CollectionSummary>(`/local/collections/${seg(id)}`, body),
    remove: (id: string) => del(`/local/collections/${seg(id)}`),
    items: (id: string) => get<T.CollectionItemEntry[]>(`/local/collections/${seg(id)}/items`),
    add: (id: string, item: T.SavableItem) => post(`/local/collections/${seg(id)}/items`, item),
    removeItem: (id: string, mediaId: string) =>
      del(`/local/collections/${seg(id)}/items/${seg(mediaId)}`),
    reorder: (id: string, media_ids: string[]) =>
      put(`/local/collections/${seg(id)}/reorder`, { media_ids }),
  },

  library: {
    list: () => get<T.LibraryItem[]>('/local/library'),
    save: (body: T.UpsertLibraryInput) => put<T.LibraryItem>('/local/library', body),
    remove: (id: string) => del(`/local/library/${seg(id)}`),
  },

  history: {
    list: (q: { media_type?: string; sort?: string; limit?: number } = {}) =>
      get<T.WatchHistoryItem[]>('/local/watch-history', q),
    save: (body: T.SaveWatchHistoryInput) => put('/local/watch-history', body),
    remove: (mediaId: string, episodeId: string) =>
      del(`/local/watch-history/${seg(mediaId)}/${seg(episodeId)}`),
    clear: (media_type?: string) => del('/local/watch-history', { media_type }),
  },

  queue: {
    list: () => get<T.QueueItem[]>('/local/queue'),
    add: (items: T.QueueItemInput[], mode: T.QueueMode) =>
      post<T.QueueItem[]>('/local/queue', { items, mode }),
    remove: (id: string) => del(`/local/queue/${seg(id)}`),
    clear: () => del('/local/queue'),
  },

  searchHistory: {
    list: () => get<T.SearchHistoryEntry[]>('/local/search-history', { limit: 8 }),
    remove: (query?: string, scope?: string) => del('/local/search-history', { query, scope }),
  },

  storage: {
    summary: () => get<T.StorageSummary>('/local/storage'),
    clean: () =>
      post<{ expired_metadata_removed: number; vacuumed: boolean }>('/local/storage/clean-cache'),
  },

  backup: {
    export: () => get<unknown>('/local/backup/export'),
    import: (backup_json: string, merge: boolean) =>
      post<T.BackupImportSummary>('/local/backup/import', { backup_json, merge }),
  },

  profiles: {
    list: () => get<T.ProfileInfo[]>('/local/profiles'),
    create: (body: { name: string; avatar_color?: string; pin?: string; is_kids?: boolean }) =>
      post<T.ProfileInfo>('/local/profiles', body),
    update: (
      id: string,
      body: { name?: string; avatar_color?: string; pin?: string; is_kids?: boolean },
    ) => patch<T.ProfileInfo>(`/local/profiles/${seg(id)}`, body),
    remove: (id: string) => del(`/local/profiles/${seg(id)}`),
    switch: (id: string, pin?: string) =>
      post<T.ProfileInfo>(`/local/profiles/${seg(id)}/switch`, { pin }),
  },

  playback: {
    resolve: (media_id: string, episode_id: string, fallback_stream = '') =>
      post<T.PlaybackTarget>('/local/playback/resolve', { media_id, episode_id, fallback_stream }),
  },

  downloads: {
    list: () => get<T.DownloadJob[]>('/local/downloads'),
    start: (body: {
      media_id: string
      episode_id: string
      stream_url: string
      headers?: Record<string, string>
    }) => post<{ download_id: string }>('/local/downloads', body),
    remove: (id: string) => del(`/local/downloads/${seg(id)}`),
  },

  folders: {
    list: () => get<T.LocalMediaFolder[]>('/local/folders'),
    add: (body: { path: string; media_type: string; recursive: boolean }) =>
      post<T.LocalMediaFolder>('/local/folders', body),
    remove: (id: string) => del(`/local/folders/${seg(id)}`),
    scan: (id: string, auto_match: boolean) =>
      post<T.LocalScanSummary>(`/local/folders/${seg(id)}/scan`, { auto_match, prune_missing: true }),
  },

  local: {
    list: (media_type?: string, q?: string) =>
      get<T.LocalMediaItem[]>('/local/media', { media_type, q }),
    get: (id: string) => get<T.LocalMediaItem>(`/local/media/${seg(id)}`),
    import: (body: { file_path: string; media_type?: string; auto_match?: boolean }) =>
      post<T.LocalMediaItem>('/local/media/import', body),
    update: (id: string, body: T.UpdateLocalMediaInput) =>
      patch<T.LocalMediaItem>(`/local/media/${seg(id)}`, body),
    remove: (id: string, delete_file: boolean) => del(`/local/media/${seg(id)}`, { delete_file }),
    match: (id: string, body: { query?: string; media_type?: string }) =>
      post<T.LocalMediaItem>(`/local/media/${seg(id)}/auto-match`, body),
    streamUrl: (id: string) => `${API_BASE}/local/media/${seg(id)}/stream`,
    /** Body biner mentah, bukan multipart. XHR dipakai karena fetch tidak melaporkan progres unggah. */
    upload: (
      file: File,
      opts: { media_type?: string; auto_match: boolean },
      onProgress: (ratio: number) => void,
    ) =>
      new Promise<T.LocalMediaItem>((resolve, reject) => {
        const xhr = new XMLHttpRequest()
        xhr.open('POST', url('/local/media/upload', { filename: file.name, ...opts }))
        xhr.setRequestHeader('Content-Type', 'application/octet-stream')
        xhr.upload.onprogress = (e) => e.lengthComputable && onProgress(e.loaded / e.total)
        xhr.onerror = () => reject(new ApiError('ENGINE_OFFLINE', 'Unggahan terputus.'))
        xhr.onload = () => {
          unwrap<T.LocalMediaItem>(new Response(xhr.responseText, { status: xhr.status })).then(
            resolve,
            reject,
          )
        }
        xhr.send(file)
      }),
  },

  sources: {
    list: () => get<T.ScrapingSource[]>('/system/sources'),
    ping: () => get<T.SourcePingResult[]>('/system/sources/ping'),
    update: (
      id: string,
      body: { base_url?: string; search_path_template?: string; is_enabled?: boolean },
    ) => patch<T.ScrapingSource>(`/system/sources/${seg(id)}`, body),
    sync: (config_url: string) =>
      post<{ config_version: number | string }>('/system/sources/sync', { config_url }),
  },

  settings: {
    get: (key: string) => get<{ key: string; value: string | null }>(`/system/settings/${seg(key)}`),
    set: (key: string, value: string | null) => put(`/system/settings/${seg(key)}`, { value }),
  },
}
