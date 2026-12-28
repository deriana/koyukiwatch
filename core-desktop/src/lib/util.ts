import type { HomeCardItem, LocalMediaItem, MediaItem, MediaType, SavableItem } from './types'

export const isTauri = '__TAURI_INTERNALS__' in window

export function clock(seconds: number) {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00'
  const s = Math.floor(seconds)
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const rest = String(s % 60).padStart(2, '0')
  return h ? `${h}:${String(m).padStart(2, '0')}:${rest}` : `${m}:${rest}`
}

export function bytes(n: number) {
  if (n < 1024) return `${n} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let value = n / 1024
  let i = 0
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024
    i++
  }
  return `${value.toLocaleString('id-ID', { maximumFractionDigits: value < 10 ? 1 : 0 })} ${units[i]}`
}

export const count = (n: number) => n.toLocaleString('id-ID')

/** Timestamp engine disimpan dalam detik Unix. */
export const dateOf = (unixSeconds: number) =>
  new Date(unixSeconds * 1000).toLocaleString('id-ID', { dateStyle: 'medium', timeStyle: 'short' })

export const TYPE_LABEL: Record<MediaType, string> = {
  anime: 'Anime',
  movie: 'Film',
  series: 'Series',
  music: 'Musik',
  local: 'Lokal',
}

export function asMediaType(category: string): MediaType {
  return category in TYPE_LABEL ? (category as MediaType) : 'movie'
}

/** Film dan musik tidak punya episode, tetapi rute DELETE history butuh segmen yang tidak kosong. */
export const SINGLE_EPISODE = 'main'

const qs = (o: Record<string, string | undefined>) => {
  const p = new URLSearchParams()
  for (const [k, v] of Object.entries(o)) if (v) p.set(k, v)
  return p.toString()
}

export const titleHref = (kind: string, source: string, pageUrl: string) =>
  `/title/${kind}?${qs({ source, url: pageUrl })}`

export const watchHref = (o: {
  kind: string
  source: string
  url: string
  mediaId?: string
  episodeId?: string
}) => `/watch/${o.kind}?${qs({ source: o.source, url: o.url, id: o.mediaId, ep: o.episodeId })}`

export const artistHref = (name: string) => `/music/artist/${encodeURIComponent(name)}`

export const cardToSavable = (c: MediaItem | HomeCardItem): SavableItem => ({
  media_id: c.media_id,
  media_type: asMediaType(c.category),
  source_id: c.source_id,
  title: c.raw_title,
  subtitle: 'subtitle_meta' in c ? c.subtitle_meta : null,
  thumbnail_url: c.thumbnail_url,
  page_url: c.page_url,
})

export const localToSavable = (m: LocalMediaItem): SavableItem => ({
  media_id: m.local_id,
  media_type: m.media_type === 'music' ? 'music' : 'local',
  source_id: 'local',
  title: m.title,
  subtitle: m.artist ?? m.episode_label,
  thumbnail_url: m.poster_url,
  page_url: `local:${m.local_id}`,
})

/** Tautan untuk item tersimpan apa pun. Musik diputar langsung sehingga tidak punya halaman. */
export function itemHref(i: {
  media_type: MediaType
  source_id: string
  media_id: string
  page_url: string
}): string | null {
  if (i.source_id === 'local') return i.media_type === 'music' ? null : `/local/play/${i.media_id}`
  if (i.media_type === 'music' || !i.page_url) return null
  return titleHref(i.media_type, i.source_id, i.page_url)
}

/** Job unduhan di engine hanya menyimpan ID, jadi judulnya dicatat di sisi FE. */
export interface DownloadLabel {
  title: string
  episode?: string
  thumbnail_url?: string | null
  media_type: MediaType
  source_id: string
  page_url: string
}
const LABELS = 'core.download-labels'
export function downloadLabels(): Record<string, DownloadLabel> {
  try {
    return JSON.parse(localStorage.getItem(LABELS) ?? '{}')
  } catch {
    return {}
  }
}
export const labelKey = (mediaId: string, episodeId: string) => `${mediaId}|${episodeId}`
export function rememberDownload(mediaId: string, episodeId: string, label: DownloadLabel) {
  localStorage.setItem(
    LABELS,
    JSON.stringify({ ...downloadLabels(), [labelKey(mediaId, episodeId)]: label }),
  )
}

export function toVtt(text: string) {
  const body = text.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n')
  if (body.startsWith('WEBVTT')) return body
  return `WEBVTT\n\n${body.replace(/(\d{1,2}:\d{2}:\d{2}),(\d{3})/g, '$1.$2')}`
}
