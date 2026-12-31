import { useQuery } from '@tanstack/react-query'
import { Bookmark, Check, Film, HardDrive, Layers, Pause, Play, Tv } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { Link } from 'react-router'
import { MediaCard, Poster, SavedCard, Shelf } from '../components/cards'
import { SaveMenu } from '../components/SaveMenu'
import { SearchBox } from '../components/Shell'
import { Art, Empty, ErrorState, Progress } from '../components/ui'
import { api } from '../lib/api'
import { ascending } from '../lib/episodes'
import { keys, useDownloads, useLibraryItem, useSaveToLibrary, useTitle } from '../lib/hooks'
import { sourceShort } from '../lib/sources'
import type { MediaDetailResponse, SavableItem, WatchHistoryItem } from '../lib/types'
import {
  asMediaType,
  cleanSynopsis,
  clock,
  downloadLabels,
  hdImageUrl,
  labelKey,
  titleHref,
  TYPE_LABEL,
  watchHref,
} from '../lib/util'

const heroDetailKey = (kind: string, source: string, url: string) => ['title', kind, source, url]

export const historyHref = (h: WatchHistoryItem) =>
  h.source_id === 'local'
    ? `/local/play/${h.media_id}`
    : watchHref({
        kind: h.media_type,
        source: h.source_id,
        url: h.page_url,
        mediaId: h.media_id,
        episodeId: h.episode_id,
      })

export const historyToSavable = (h: WatchHistoryItem): SavableItem => {
  const [artist, ...rest] = h.title.split(' - ')
  const song = h.media_type === 'music' && rest.length > 0
  return {
    media_id: h.media_id,
    media_type: h.media_type,
    source_id: h.source_id,
    title: song ? rest.join(' - ') : h.title,
    subtitle: song ? artist : null,
    thumbnail_url: h.thumbnail_url,
    page_url: h.page_url,
  }
}

interface SlideItem {
  key: string
  mediaId: string
  sourceId: string
  pageUrl: string
  title: string
  cleanTitle?: string | null
  backdrop: string | null
  poster: string | null
  kind: string
  play: string
  detail: string | null
  rating?: number | null
  year?: number | null
  genres?: string[]
  resume?: { at: number; of: number }
  overview?: string | null
  savable?: SavableItem
}

const nonEmpty = (v: string | null | undefined) => (v && v.trim() ? v.trim() : null)
const SLIDE_INTERVAL_MS = 8000
const MAX_AUTO_CYCLES = 4

type FitMode = 'full' | 'thin-banner' | 'crisp-right'

/**
 * Menampilkan gambar banner secara tajam tanpa over-upscale:
 * - Landscape HD asli (>=1000x540): tampil penuh edge-to-edge.
 * - Banner tipis ultra-lebar (mis. AniList 1900x400): tidak di-zoom paksa secara vertikal,
 *   ditampilkan pada tinggi native-nya yang tajam agar tidak pecah/burik.
 * - Poster potret atau resolusi menengah (<1000px lebar): diposisikan tajam di sisi kanan
 *   pada rasio naturalnya sehingga piksel tetap jernih 1:1.
 */
export function HeroMediaImg({
  src,
  fallback,
  className = 'kp-hero-img',
}: {
  src: string | null
  fallback: string | null
  className?: string
}) {
  const [useFallback, setUseFallback] = useState(false)
  const [failed, setFailed] = useState(false)
  const [fitMode, setFitMode] = useState<FitMode>('full')

  useEffect(() => {
    setUseFallback(false)
    setFailed(false)
    setFitMode('full')
  }, [src, fallback])

  const active = !failed ? (useFallback ? fallback : src) : null
  if (!active) return <div className="hero-backdrop-fallback" />

  return (
    <img
      key={active}
      src={active}
      alt=""
      className={`${className} is-${fitMode}`}
      width={1600}
      height={900}
      fetchPriority="high"
      decoding="async"
      onLoad={(e) => {
        const { naturalWidth: w, naturalHeight: h } = e.currentTarget
        if (!w || !h) return
        const ratio = w / h
        if (ratio > 2.4 || (w >= 900 && h < 500)) {
          setFitMode('thin-banner')
        } else if (h > w || w < 960) {
          setFitMode('crisp-right')
        } else {
          setFitMode('full')
        }
      }}
      onError={() => {
        if (!useFallback && fallback && fallback !== src) setUseFallback(true)
        else setFailed(true)
      }}
    />
  )
}

function WatchLaterInline({ item }: { item: SavableItem }) {
  const saved = useLibraryItem(item.media_id)
  const save = useSaveToLibrary()
  const isSaved = !!saved?.is_favorite || saved?.status === 'planned'
  return (
    <button
      type="button"
      className={`kp-hero-ghost-link ${isSaved ? 'is-saved' : ''}`}
      aria-pressed={isSaved}
      onClick={() => save(item, { is_favorite: !saved?.is_favorite, status: saved?.status ?? 'planned' })}
    >
      {isSaved ? <Check size={15} aria-hidden="true" /> : <Bookmark size={15} aria-hidden="true" />}
      <span>{isSaved ? 'Disimpan' : 'Tonton nanti'}</span>
    </button>
  )
}

function KinoHero({ slides }: { slides: SlideItem[] }) {
  const [index, setIndex] = useState(0)
  const [paused, setPaused] = useState(() =>
    typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches,
  )
  const [hovered, setHovered] = useState(false)
  const [ticks, setTicks] = useState(0)

  const count = slides.length
  const safeIndex = count > 0 ? index % count : 0
  const baseCurrent = slides[safeIndex]

  const enriched = useQuery({
    queryKey: heroDetailKey(baseCurrent?.kind ?? '', baseCurrent?.sourceId ?? '', baseCurrent?.pageUrl ?? ''),
    queryFn: () => api.title.detail(baseCurrent!.kind, baseCurrent!.sourceId, baseCurrent!.pageUrl),
    enabled: !!baseCurrent?.pageUrl && baseCurrent.sourceId !== 'local',
    staleTime: 15 * 60_000,
    retry: false,
  })

  const current = useMemo(() => {
    if (!baseCurrent) return undefined
    const d = enriched.data as MediaDetailResponse | undefined
    if (!d) return baseCurrent
    const m = d.metadata
    const firstEp = ascending(d.episodes)[0]
    const batchOnly = d.batch_packages.length > 0 && !d.episodes.length
    const directPlay =
      !batchOnly && (d.episodes.length > 0 || baseCurrent.kind !== 'anime')
        ? watchHref({
            kind: baseCurrent.kind,
            source: d.source_id,
            url: d.page_url,
            mediaId: d.media_id,
            episodeId: firstEp?.episode_id,
          })
        : baseCurrent.play
    const bestPoster = nonEmpty(m?.poster_url) ?? nonEmpty(d.poster_url) ?? baseCurrent.poster
    return {
      ...baseCurrent,
      cleanTitle: nonEmpty(m?.clean_title),
      backdrop: nonEmpty(m?.backdrop_url) ?? baseCurrent.backdrop,
      poster: bestPoster,
      overview: cleanSynopsis(m?.overview) ?? cleanSynopsis(d.synopsis) ?? cleanSynopsis(baseCurrent.overview),
      rating: m?.rating ?? baseCurrent.rating,
      year: m?.release_year ?? baseCurrent.year,
      genres: m?.genres ?? baseCurrent.genres,
      play: directPlay,
      savable: baseCurrent.savable ? { ...baseCurrent.savable, thumbnail_url: bestPoster } : undefined,
    }
  }, [baseCurrent, enriched.data])

  useEffect(() => {
    if (count <= 1 || paused || hovered) return
    if (ticks >= count * MAX_AUTO_CYCLES) return
    const timer = window.setInterval(() => {
      setIndex((i) => (i + 1) % count)
      setTicks((t) => t + 1)
    }, SLIDE_INTERVAL_MS)
    return () => clearInterval(timer)
  }, [count, paused, hovered, ticks])

  if (!current) return null

  const trueBackdropRaw = nonEmpty(current.backdrop)
  const posterRaw = nonEmpty(current.poster)
  const isAniListThinBanner = !!trueBackdropRaw?.includes('anilistcdn/media/anime/banner/')
  // Untuk AniList yang bannernya tipis (1900x400), gunakan poster cover HD agar tidak burik karena over-zoom vertikal
  const primaryRaw = isAniListThinBanner ? (posterRaw ?? trueBackdropRaw) : (trueBackdropRaw ?? posterRaw)
  const primaryHd = hdImageUrl(primaryRaw, isAniListThinBanner ? 'poster' : 'backdrop')
  const typeLabel = TYPE_LABEL[asMediaType(current.kind)]
  const originLabel = sourceShort(current.sourceId)

  const metaParts = [
    current.year ? String(current.year) : null,
    typeLabel,
    current.genres?.slice(0, 2).join(', ') ?? null,
    current.rating ? `★ ${current.rating.toLocaleString('id-ID', { maximumFractionDigits: 1 })}` : null,
  ].filter(Boolean) as string[]

  const nextSlides = Array.from({ length: Math.min(3, Math.max(0, count - 1)) }, (_, offset) => {
    const idx = (safeIndex + offset + 1) % count
    return { idx, slide: slides[idx]! }
  })

  const showCleanSubtitle =
    current.cleanTitle && current.cleanTitle.toLowerCase() !== current.title.toLowerCase()

  return (
    <section
      className="kp-hero"
      aria-roledescription="carousel"
      aria-label="Sorotan tontonan utama"
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      onFocus={() => setHovered(true)}
      onBlur={(e) => !e.currentTarget.contains(e.relatedTarget) && setHovered(false)}
    >
      <div className="kp-hero-bg" aria-hidden="true">
        <HeroMediaImg src={primaryHd} fallback={primaryRaw} />
        <div className="kp-hero-scrim" />
      </div>

      <div className="kp-hero-inner">
        <div className="kp-hero-search-wrap">
          <SearchBox variant="hero" placeholder="Cari film, series, anime, atau musik..." />
        </div>

        <div className="kp-hero-copy">
          <div className="kp-hero-tag-row">
            <span className="kp-micro-tag">{originLabel ? `${typeLabel} · ${originLabel}` : typeLabel}</span>
          </div>

          <h1 className="kp-hero-title">{current.title}</h1>
          <p className="kp-hero-subtitle clip">{showCleanSubtitle ? current.cleanTitle : '\u00A0'}</p>

          <p className="kp-hero-meta nums">
            {metaParts.map((part, idx) => (
              <span key={`${part}-${idx}`} className="kp-meta-seg">
                {idx > 0 && <span className="kp-meta-dot" aria-hidden="true">·</span>}
                {part}
              </span>
            ))}
          </p>

          {current.resume ? (
            <div className="hero-resume">
              <p className="nums">
                Berhenti di {clock(current.resume.at / 1000)} dari {clock(current.resume.of / 1000)}
              </p>
              <Progress value={current.resume.at / current.resume.of} label="Progres tontonan" />
            </div>
          ) : (
            <p className="kp-hero-desc">
              {current.overview ?? `${typeLabel} pilihan terbaru yang siap diputar dari katalog aktif KoyukiWatch.`}
            </p>
          )}

          <div className="kp-hero-actions">
            <Link to={current.play} className="btn kp-pill-primary">
              <Play size={15} fill="currentColor" aria-hidden="true" />
              <span>{current.resume ? 'Lanjutkan' : 'Tonton'}</span>
            </Link>
            {current.detail && (
              <Link to={current.detail} className="kp-hero-ghost-link">
                <span>Detail</span>
              </Link>
            )}
            {current.savable && <WatchLaterInline item={current.savable} />}
            {current.savable && <SaveMenu item={current.savable} className="kp-hero-more-btn" />}
          </div>

          {nextSlides.length > 0 && (
            <div className="kp-hero-queue">
              <ul className="kp-hero-queue-list" role="tablist" aria-label="Pilih sorotan lainnya">
                {nextSlides.map(({ idx, slide }, pos) => (
                  <li key={slide.key}>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={false}
                      className={`kp-queue-title is-depth-${pos + 1}`}
                      onClick={() => setIndex(idx)}
                    >
                      {slide.title}
                    </button>
                  </li>
                ))}
              </ul>
              <button
                type="button"
                className="kp-hero-pause"
                aria-label={paused ? 'Jalankan pergantian otomatis' : 'Jeda pergantian otomatis'}
                aria-pressed={paused}
                onClick={() => {
                  setPaused((p) => !p)
                  setTicks(0)
                }}
              >
                {paused ? <Play size={13} aria-hidden="true" /> : <Pause size={13} aria-hidden="true" />}
              </button>
            </div>
          )}
        </div>
      </div>
    </section>
  )
}

const MORE: Record<string, string> = {
  anime_ongoing: '/anime/ongoing',
  anime_complete: '/anime/complete',
  anime_batch_latest: '/anime/batch',
}
export const moreHref = (rowId: string) => MORE[rowId]

export function HomePage() {
  useTitle('Beranda')
  const home = useQuery({ queryKey: keys.home, queryFn: api.home })
  const history = useQuery({ queryKey: [...keys.history, 'home'], queryFn: () => api.history.list({ limit: 60 }) })
  const downloads = useDownloads()

  const songs = history.data?.filter((h) => h.media_type === 'music').map(historyToSavable) ?? []
  const watching = history.data?.filter((h) => h.media_type !== 'music' && !h.is_completed) ?? []
  const allRemote = home.data?.rows.filter((r) => r.kind === 'remote_carousel') ?? []

  const animeRows = allRemote.filter((r) => r.row_id.startsWith('anime') || r.items[0]?.category === 'anime')
  const filmRows = allRemote.filter((r) => !animeRows.includes(r))

  const baseSlides: SlideItem[] = useMemo(() => {
    const list: SlideItem[] = []
    const seen = new Set<string>()

    for (const h of home.data?.hero ?? []) {
      if (seen.has(h.media_id)) continue
      seen.add(h.media_id)
      const detail = titleHref(h.category, h.source_id, h.page_url)
      list.push({
        key: h.media_id,
        mediaId: h.media_id,
        sourceId: h.source_id,
        pageUrl: h.page_url,
        title: h.title,
        backdrop: nonEmpty(h.backdrop_url),
        poster: nonEmpty(h.poster_url),
        kind: h.category,
        play: detail,
        detail,
        rating: h.rating,
        year: h.release_year,
        overview: h.overview,
        savable: {
          media_id: h.media_id,
          media_type: asMediaType(h.category),
          source_id: h.source_id,
          title: h.title,
          subtitle: h.release_year ? String(h.release_year) : null,
          thumbnail_url: h.poster_url,
          page_url: h.page_url,
        },
      })
      if (list.length >= 5) break
    }

    if (list.length < 5) {
      for (const row of allRemote) {
        for (const c of row.items) {
          if (seen.has(c.media_id)) continue
          seen.add(c.media_id)
          const detail = titleHref(c.category, c.source_id, c.page_url)
          list.push({
            key: c.media_id,
            mediaId: c.media_id,
            sourceId: c.source_id,
            pageUrl: c.page_url,
            title: c.raw_title,
            backdrop: null,
            poster: nonEmpty(c.thumbnail_url),
            kind: c.category,
            play: detail,
            detail,
            overview: c.subtitle_meta ? `${row.title} · ${c.subtitle_meta}` : null,
            savable: {
              media_id: c.media_id,
              media_type: asMediaType(c.category),
              source_id: c.source_id,
              title: c.raw_title,
              subtitle: c.subtitle_meta,
              thumbnail_url: c.thumbnail_url,
              page_url: c.page_url,
            },
          })
          if (list.length >= 5) break
        }
        if (list.length >= 5) break
      }
    }

    return list
  }, [home.data?.hero, allRemote])

  const labels = downloadLabels()
  const offline = (downloads.data ?? []).flatMap((d) => {
    const label = labels[labelKey(d.media_id, d.episode_id)]
    return d.status === 'completed' && label ? [{ d, label }] : []
  })
  const waiting = home.isPending && !baseSlides.length

  const spotlight = baseSlides[1] ?? baseSlides[0]
  const totalItemsCount = useMemo(
    () => allRemote.reduce((sum, r) => sum + r.items.length, 0),
    [allRemote],
  )

  const collections = useMemo(
    () => [
      {
        title: 'Anime Sedang Tayang',
        subtitle: 'Episode terbaru setiap minggu',
        to: '/anime/ongoing',
        image: animeRows[0]?.items[0]?.thumbnail_url ?? baseSlides[0]?.poster,
      },
      {
        title: 'Film & Series Pilihan',
        subtitle: 'Katalog multi-server HD',
        to: '/film',
        image: filmRows[0]?.items[0]?.thumbnail_url ?? baseSlides[2]?.poster,
      },
      {
        title: 'Anime Tamat & Batch',
        subtitle: 'Tonton maraton tanpa menunggu',
        to: '/anime/complete',
        image: animeRows[1]?.items[0]?.thumbnail_url ?? animeRows[0]?.items[1]?.thumbnail_url,
      },
      {
        title: 'Arsip Lokal & Musik',
        subtitle: 'Putar koleksi pribadi tanpa iklan',
        to: '/local',
        image: songs[0]?.thumbnail_url ?? filmRows[0]?.items[2]?.thumbnail_url,
      },
    ],
    [animeRows, filmRows, baseSlides, songs],
  )

  const firstTwoRows = allRemote.slice(0, 2)
  const restRows = allRemote.slice(2)

  return (
    <div className="home-view">
      {waiting ? (
        <div className="kp-hero hero-skeleton skeleton" aria-hidden="true" />
      ) : (
        <KinoHero slides={baseSlides} />
      )}

      <div className="kp-container kp-home-body">
        {watching.length > 0 && (
          <Shelf title="Lanjutkan menonton" more="/library/history" moreLabel="Semua riwayat">
            {watching.slice(0, 12).map((h) => (
              <Poster
                key={`${h.media_id}|${h.episode_id}`}
                title={h.title}
                image={h.thumbnail_url}
                href={historyHref(h)}
                progress={h.duration_ms ? h.last_position_ms / h.duration_ms : undefined}
                meta={TYPE_LABEL[h.media_type]}
              />
            ))}
          </Shelf>
        )}

        {firstTwoRows.map((row) => (
          <Shelf
            key={row.row_id}
            title={row.title}
            more={moreHref(row.row_id) ?? (row.row_id.startsWith('anime') ? '/anime' : '/film')}
          >
            {row.items.map((c, idx) => (
              <MediaCard key={`${c.media_id}-${idx}`} card={c} />
            ))}
          </Shelf>
        ))}

        {spotlight && (
          <section className="kp-spotlight-banner" aria-label="Sorotan katalog KoyukiWatch">
            <div className="kp-spotlight-bg" aria-hidden="true">
              <Art src={spotlight.backdrop ?? spotlight.poster} title={spotlight.title} />
              <div className="kp-spotlight-scrim" />
            </div>
            <div className="kp-spotlight-content">
              <div className="kp-spotlight-copy">
                <h2>Semua tontonan dalam satu ruang tenang</h2>
                <div className="kp-spotlight-feats">
                  <div className="kp-spotlight-feat">
                    <Film size={20} aria-hidden="true" />
                    <span className="nums">{totalItemsCount}+ judul aktif</span>
                    <small>Film, series & anime</small>
                  </div>
                  <div className="kp-spotlight-feat">
                    <Layers size={20} aria-hidden="true" />
                    <span>Multi-sumber</span>
                    <small>Filter server mati otomatis</small>
                  </div>
                  <div className="kp-spotlight-feat">
                    <HardDrive size={20} aria-hidden="true" />
                    <span>Offline & Lokal</span>
                    <small>Unduhan & arsip pribadi</small>
                  </div>
                </div>
                <div className="row wrap">
                  <Link to="/film" className="btn kp-pill-primary">
                    Jelajahi katalog
                  </Link>
                  <Link to="/local" className="btn kp-pill-outline">
                    Buka file lokal
                  </Link>
                </div>
              </div>
              <Link
                to={spotlight.detail ?? '/film'}
                className="kp-spotlight-poster"
                aria-label={`Buka ${spotlight.title}`}
              >
                <Art src={spotlight.poster} title={spotlight.title} className="tall" />
              </Link>
            </div>
          </section>
        )}

        {restRows.slice(0, 1).map((row) => (
          <Shelf
            key={row.row_id}
            title={row.title}
            more={moreHref(row.row_id) ?? (row.row_id.startsWith('anime') ? '/anime' : '/film')}
          >
            {row.items.map((c, idx) => (
              <MediaCard key={`${c.media_id}-${idx}`} card={c} />
            ))}
          </Shelf>
        ))}

        <Shelf title="Pilihan & Kategori" more="/film" moreLabel="Jelajahi">
          {collections.map((col) => (
            <Link key={col.to} to={col.to} className="kp-collection-tile">
              <Art src={col.image} title={col.title} />
              <span className="kp-collection-scrim" aria-hidden="true" />
              <span className="kp-collection-copy">
                <strong>{col.title}</strong>
                <span>{col.subtitle}</span>
              </span>
            </Link>
          ))}
        </Shelf>

        {restRows.slice(1).map((row) => (
          <Shelf
            key={row.row_id}
            title={row.title}
            more={moreHref(row.row_id) ?? (row.row_id.startsWith('anime') ? '/anime' : '/film')}
          >
            {row.items.map((c, idx) => (
              <MediaCard key={`${c.media_id}-${idx}`} card={c} />
            ))}
          </Shelf>
        ))}

        {offline.length > 0 && (
          <Shelf title="Tersedia offline" more="/library/downloads" moreLabel="Kelola unduhan">
            {offline.slice(0, 10).map(({ d, label }) => (
              <Poster
                key={d.download_id}
                title={label.title}
                image={label.thumbnail_url}
                meta={label.episode}
                href={watchHref({
                  kind: label.media_type,
                  source: label.source_id,
                  url: label.page_url,
                  mediaId: d.media_id,
                  episodeId: d.episode_id,
                })}
              />
            ))}
          </Shelf>
        )}

        {songs.length > 0 && (
          <Shelf title="Terakhir didengar" more="/music" moreLabel="Buka musik">
            {songs.slice(0, 10).map((s) => (
              <SavedCard key={s.media_id} item={s} siblings={songs} />
            ))}
          </Shelf>
        )}

        {home.isError && <ErrorState error={home.error} retry={() => void home.refetch()} />}
        {home.isSuccess && !allRemote.length && (
          <Empty title="Sumber online tidak menjawab">
            <p className="muted">Domain sumber mungkin berpindah. File lokal dan unduhan tetap bisa diputar.</p>
            <Link to="/settings/sources" className="btn btn-secondary">
              Periksa sumber
            </Link>
          </Empty>
        )}
      </div>

      <footer className="kp-footer">
        <div className="kp-footer-inner">
          <nav className="kp-footer-links" aria-label="Tautan cepat">
            <Link to="/">Beranda</Link>
            <Link to="/film">Film & Series</Link>
            <Link to="/anime">Anime</Link>
            <Link to="/music">Musik</Link>
            <Link to="/local">File Lokal</Link>
            <Link to="/library">Perpustakaan</Link>
            <Link to="/settings">Pengaturan</Link>
          </nav>
          <p className="kp-footer-meta">
            <Tv size={14} aria-hidden="true" />
            <span>KoyukiWatch · Ruang nonton & arsip media lokal</span>
          </p>
        </div>
      </footer>
    </div>
  )
}
