import type { ScrapingSource } from './types'

export interface SourceMeta {
  id: string
  name: string
  short: string
  category: 'anime' | 'movie' | 'music' | 'local'
  musicKey?: 'ytmusic' | 'soundcloud'
}

export const KNOWN_SOURCES: Record<string, SourceMeta> = {
  src_film_01: {
    id: 'src_film_01',
    name: 'IDLIX',
    short: 'IDLIX',
    category: 'movie',
  },
  src_film_02: {
    id: 'src_film_02',
    name: 'Layarkaca21',
    short: 'LK21',
    category: 'movie',
  },
  src_anime_01: {
    id: 'src_anime_01',
    name: 'Otakudesu',
    short: 'Otakudesu',
    category: 'anime',
  },
  src_anime_02: {
    id: 'src_anime_02',
    name: 'Kusonime',
    short: 'Kusonime',
    category: 'anime',
  },
  src_music_01: {
    id: 'src_music_01',
    name: 'YouTube Music',
    short: 'YT Music',
    category: 'music',
    musicKey: 'ytmusic',
  },
  ytmusic: {
    id: 'ytmusic',
    name: 'YouTube Music',
    short: 'YT Music',
    category: 'music',
    musicKey: 'ytmusic',
  },
  src_music_02: {
    id: 'src_music_02',
    name: 'SoundCloud',
    short: 'SoundCloud',
    category: 'music',
    musicKey: 'soundcloud',
  },
  soundcloud: {
    id: 'soundcloud',
    name: 'SoundCloud',
    short: 'SoundCloud',
    category: 'music',
    musicKey: 'soundcloud',
  },
  local: {
    id: 'local',
    name: 'File Lokal',
    short: 'Lokal',
    category: 'local',
  },
}

/** Mengubah source_id menjadi nama sumber yang mudah dikenali pengguna. */
export function sourceName(sourceId: string | null | undefined, baseUrl?: string): string {
  if (!sourceId) return 'Sumber'
  const known = KNOWN_SOURCES[sourceId]
  if (known) return known.name
  if (baseUrl) {
    try {
      return new URL(baseUrl).hostname.replace(/^www\./, '')
    } catch {
      // Abaikan URL tidak valid, pakai ID mentah di bawah.
    }
  }
  return sourceId
}

/** Label pendek sumber untuk metadata kartu poster. */
export function sourceShort(sourceId: string | null | undefined): string | null {
  if (!sourceId) return null
  return KNOWN_SOURCES[sourceId]?.short ?? sourceId
}

/** Menyamakan ID sumber musik (`src_music_01` <-> `ytmusic`, `src_music_02` <-> `soundcloud`). */
export function normalizeMusicSource(id: string | null | undefined): 'all' | 'ytmusic' | 'soundcloud' {
  if (!id || id === 'all') return 'all'
  if (id === 'ytmusic' || id === 'src_music_01') return 'ytmusic'
  if (id === 'soundcloud' || id === 'src_music_02') return 'soundcloud'
  return 'all'
}

/** Mengecek apakah suatu item cocok dengan nilai filter sumber yang sedang dipilih. */
export function matchesSourceFilter(itemSourceId: string | null | undefined, filterValue: string): boolean {
  if (!filterValue || filterValue === 'all') return true
  if (!itemSourceId) return false
  if (itemSourceId === filterValue) return true
  const a = KNOWN_SOURCES[itemSourceId]?.musicKey
  const b = KNOWN_SOURCES[filterValue]?.musicKey
  return !!a && a === b
}

/** Mengambil daftar opsi filter sumber aktif dari `/system/sources` sesuai kategori halaman. */
export function buildSourceOptions(
  sources: ScrapingSource[] | undefined,
  category: 'movie' | 'anime' | 'music' | 'remote' | 'all',
  useMusicKeys = false,
): { value: string; label: string }[] {
  const opts: { value: string; label: string }[] = [{ value: 'all', label: 'Semua sumber' }]
  const list = (sources ?? []).filter((s) => s.is_enabled && s.source_id !== 'example_ref')

  const seen = new Set<string>(['all'])
  const push = (val: string, label: string) => {
    if (!seen.has(val)) {
      seen.add(val)
      opts.push({ value: val, label })
    }
  }

  for (const s of list) {
    const cat = s.category.toLowerCase()
    const match =
      category === 'all' ||
      (category === 'remote' && cat !== 'music') ||
      (category === 'movie' && (cat === 'movie' || cat === 'series' || cat === 'film')) ||
      (category === 'anime' && cat === 'anime') ||
      (category === 'music' && cat === 'music')
    if (!match) continue

    const meta = KNOWN_SOURCES[s.source_id]
    const value = useMusicKeys && meta?.musicKey ? meta.musicKey : s.source_id
    push(value, sourceName(s.source_id, s.base_url))
  }

  // Fallback bila query /system/sources belum selesai dimuat
  if (opts.length === 1) {
    if (category === 'movie' || category === 'remote' || category === 'all') {
      push('src_film_01', 'IDLIX')
      push('src_film_02', 'Layarkaca21')
    }
    if (category === 'anime' || category === 'remote' || category === 'all') {
      push('src_anime_01', 'Otakudesu')
      push('src_anime_02', 'Kusonime')
    }
    if (category === 'music' || category === 'all') {
      push(useMusicKeys ? 'ytmusic' : 'src_music_01', 'YouTube Music')
      push(useMusicKeys ? 'soundcloud' : 'src_music_02', 'SoundCloud')
    }
  }

  if (category === 'all') {
    push('local', 'File Lokal')
  }

  return opts
}
