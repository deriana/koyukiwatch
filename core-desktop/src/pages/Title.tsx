import { useQuery } from '@tanstack/react-query'
import {
  ArrowDownUp,
  ArrowLeft,
  Bookmark,
  Check,
  CheckCircle2,
  Disc3,
  ExternalLink,
  Film,
  Play,
  Search,
  Star,
} from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router'
import { SaveMenu, STATUS_LABEL } from '../components/SaveMenu'
import { Art, Button, Empty, ErrorState, Field, Progress } from '../components/ui'
import { api } from '../lib/api'
import { ascending, episodeLabel } from '../lib/episodes'
import { keys, useLibraryItem, useSaveToLibrary, useTitle } from '../lib/hooks'
import { sourceName } from '../lib/sources'
import type { BatchPackage, CreditPerson, LibraryStatus, MediaDetailResponse, SavableItem } from '../lib/types'
import { asMediaType, cleanSynopsis, hdImageUrl, TYPE_LABEL, watchHref } from '../lib/util'
import { HeroMediaImg } from './Home'

export const detailKey = (kind: string, source: string, url: string) => ['title', kind, source, url]

const nonEmpty = (v: string | null | undefined) => (v && v.trim() ? v.trim() : null)
const EP_PAGE_SIZE = 20

function StarRatingBar({ item }: { item: SavableItem }) {
  const saved = useLibraryItem(item.media_id)
  const save = useSaveToLibrary()
  const [hover, setHover] = useState(0)
  const currentStars = saved?.user_rating ? Math.round(saved.user_rating / 2) : 0
  const active = hover || currentStars

  return (
    <div
      className="kp-stars"
      role="group"
      aria-label="Beri rating 1 sampai 5 bintang"
      onMouseLeave={() => setHover(0)}
    >
      {[1, 2, 3, 4, 5].map((star) => {
        const filled = star <= active
        return (
          <button
            key={star}
            type="button"
            className={`kp-star-btn ${filled ? 'is-filled' : ''}`}
            aria-label={`Beri nilai ${star} dari 5 bintang (${star * 2}/10)`}
            aria-pressed={star === currentStars}
            onMouseEnter={() => setHover(star)}
            onClick={() => save(item, { user_rating: star * 2 })}
          >
            <Star size={18} fill={filled ? 'currentColor' : 'none'} aria-hidden="true" />
          </button>
        )
      })}
    </div>
  )
}

function CastSection({ credits }: { credits: CreditPerson[] }) {
  const [expanded, setExpanded] = useState(false)
  const people = credits.filter((c) => c.role_type !== 'director')
  if (!people.length) return null

  const visible = expanded ? people : people.slice(0, 10)
  const hasMore = people.length > 10

  return (
    <section className="ms-section" aria-labelledby="cast-heading">
      <header className="ms-section-head">
        <h2 id="cast-heading">Pemeran & Pengisi Suara</h2>
        {hasMore && (
          <Button variant="quiet" onClick={() => setExpanded((v) => !v)}>
            {expanded ? 'Tampilkan lebih sedikit' : `Lihat semua (${people.length})`}
          </Button>
        )}
      </header>

      <ul className="ms-cast-grid">
        {visible.map((p, i) => (
          <li key={`${p.name}-${i}`} className="ms-cast-item">
            {p.avatar_url ? (
              <img src={p.avatar_url} alt={p.name} className="ms-cast-avatar" width={44} height={44} loading="lazy" />
            ) : (
              <span className="ms-cast-avatar ms-cast-initial" aria-hidden="true">
                {p.name.trim().charAt(0).toUpperCase()}
              </span>
            )}
            <span className="grow min-w-0">
              <span className="strong block clip">{p.name}</span>
              {p.character && <span className="small muted block clip">{p.character}</span>}
            </span>
          </li>
        ))}
      </ul>
    </section>
  )
}

export function LinkGroups({ groups }: { groups: BatchPackage['qualities'] }) {
  return (
    <dl className="ms-spec-list">
      {groups.map((g, i) => (
        <div key={`${g.quality}-${i}`} className="ms-spec-row">
          <dt>{g.quality}</dt>
          <dd className="row wrap">
            {g.links.map((l) => (
              <a key={l.url} href={l.url} target="_blank" rel="noreferrer noopener" className="btn btn-secondary btn-sm">
                {l.host}
                <ExternalLink size={14} aria-hidden="true" />
              </a>
            ))}
          </dd>
        </div>
      ))}
    </dl>
  )
}

function MyRecord({ item }: { item: SavableItem }) {
  const saved = useLibraryItem(item.media_id)
  const save = useSaveToLibrary()
  const [notes, setNotes] = useState<string | null>(null)
  return (
    <section className="ms-section" aria-labelledby="record-heading">
      <header className="ms-section-head">
        <h2 id="record-heading">Catatan & Penilaian Saya</h2>
        <StarRatingBar item={item} />
      </header>
      <div className="record-fields">
        <Field label="Status">
          {(id) => (
            <select
              id={id}
              className="input"
              value={saved?.status ?? 'none'}
              onChange={(e) => save(item, { status: e.target.value as LibraryStatus })}
            >
              <option value="none">Belum ditandai</option>
              {Object.entries(STATUS_LABEL).map(([v, l]) => (
                <option key={v} value={v}>
                  {l}
                </option>
              ))}
            </select>
          )}
        </Field>
        <Field label="Nilai saya">
          {(id) => (
            <select
              id={id}
              className="input"
              value={saved?.user_rating ?? ''}
              onChange={(e) => e.target.value && save(item, { user_rating: Number(e.target.value) })}
            >
              <option value="" disabled>
                Belum dinilai
              </option>
              {Array.from({ length: 10 }, (_, i) => 10 - i).map((n) => (
                <option key={n} value={n}>
                  {n} dari 10
                </option>
              ))}
            </select>
          )}
        </Field>
        <Field label="Catatan">
          {(id) => (
            <textarea
              id={id}
              className="input"
              rows={2}
              placeholder="Tulis kesan atau catatan tontonan..."
              value={notes ?? saved?.notes ?? ''}
              onChange={(e) => setNotes(e.target.value)}
              onBlur={() => {
                if (notes !== null && notes !== (saved?.notes ?? '')) save(item, { notes })
              }}
            />
          )}
        </Field>
      </div>
    </section>
  )
}

function EpisodeCardsGrid({
  detail,
  kind,
  thumbFallback,
}: {
  detail: MediaDetailResponse
  kind: string
  thumbFallback: string | null
}) {
  const [newest, setNewest] = useState(false)
  const [filter, setFilter] = useState('')
  const [page, setPage] = useState(0)

  const history = useQuery({
    queryKey: [...keys.history, 'all'],
    queryFn: () => api.history.list({ limit: 200 }),
  })

  const up = useMemo(() => ascending(detail.episodes), [detail.episodes])
  const ordered = useMemo(() => (newest ? up.toReversed() : up), [up, newest])
  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase()
    if (!q) return ordered
    return ordered.filter((e, idx) => {
      const label = episodeLabel(e).toLowerCase()
      return label.includes(q) || e.title.toLowerCase().includes(q) || String(idx + 1).includes(q)
    })
  }, [ordered, filter])

  const totalPages = Math.max(1, Math.ceil(filtered.length / EP_PAGE_SIZE))
  const safePage = Math.min(page, totalPages - 1)
  const visible = filtered.slice(safePage * EP_PAGE_SIZE, (safePage + 1) * EP_PAGE_SIZE)

  useEffect(() => {
    setPage(0)
  }, [filter, newest, detail.media_id])

  return (
    <div className="kp-episodes-block">
      <div className="kp-ep-toolbar">
        {totalPages > 1 ? (
          <div className="kp-season-nums" role="tablist" aria-label="Halaman daftar episode">
            {Array.from({ length: totalPages }, (_, i) => (
              <button
                key={i}
                type="button"
                role="tab"
                aria-selected={i === safePage}
                className={`kp-season-num nums ${i === safePage ? 'is-active' : ''}`}
                onClick={() => setPage(i)}
              >
                {i + 1}
              </button>
            ))}
          </div>
        ) : (
          <span className="small muted nums">{detail.episodes.length} episode tersedia</span>
        )}

        <div className="row wrap">
          {detail.episodes.length > 10 && (
            <label className="kp-inline-search">
              <Search size={14} aria-hidden="true" />
              <span className="sr-only">Cari episode</span>
              <input
                type="search"
                placeholder="Cari episode..."
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
              />
            </label>
          )}
          {detail.episodes.length > 1 && (
            <button type="button" className="kp-sort-ghost" onClick={() => setNewest(!newest)}>
              <ArrowDownUp size={14} aria-hidden="true" />
              <span>{newest ? 'Terbaru dulu' : 'Dari episode awal'}</span>
            </button>
          )}
        </div>
      </div>

      {visible.length === 0 ? (
        <Empty title="Episode tidak ditemukan">
          <p className="muted">Tidak ada episode yang cocok dengan "{filter}".</p>
          <Button onClick={() => setFilter('')}>Tampilkan semua episode</Button>
        </Empty>
      ) : (
        <ol className="kp-ep-grid">
          {visible.map((e) => {
            const epNum = up.findIndex((x) => x.episode_id === e.episode_id) + 1
            const seen = history.data?.find((h) => h.media_id === detail.media_id && h.episode_id === e.episode_id)
            const inProgress = seen && seen.duration_ms > 0 && !seen.is_completed
            return (
              <li key={e.episode_id}>
                <Link
                  className={`kp-ep-card ${seen?.is_completed ? 'is-watched' : ''}`}
                  title={e.title}
                  to={watchHref({
                    kind,
                    source: detail.source_id,
                    url: detail.page_url,
                    mediaId: detail.media_id,
                    episodeId: e.episode_id,
                  })}
                >
                  <span className="kp-ep-thumb">
                    <Art src={thumbFallback} title={episodeLabel(e)} />
                    <span className="kp-ep-thumb-scrim" aria-hidden="true" />
                    <span className="kp-ep-center-cue" aria-hidden="true">
                      <span className="kp-ep-play-dot">
                        <Play size={14} fill="currentColor" />
                      </span>
                      {seen?.is_completed ? (
                        <span className="kp-ep-state-label">
                          <CheckCircle2 size={11} aria-hidden="true" /> Ditonton
                        </span>
                      ) : inProgress ? (
                        <span className="kp-ep-state-label">Lanjutkan</span>
                      ) : null}
                    </span>
                    {inProgress && (
                      <Progress value={seen.last_position_ms / seen.duration_ms} label="Progres episode" />
                    )}
                  </span>
                  <span className="kp-ep-card-title clip">{episodeLabel(e)}</span>
                  <span className="kp-ep-card-sub nums">
                    EPISODE {epNum}
                    {e.released_at ? ` · ${e.released_at}` : ''}
                  </span>
                </Link>
              </li>
            )
          })}
        </ol>
      )}
    </div>
  )
}

export function detailToSavable(d: MediaDetailResponse): SavableItem {
  return {
    media_id: d.media_id,
    media_type: asMediaType(d.category),
    source_id: d.source_id,
    title: d.raw_title,
    subtitle: d.metadata?.release_year ? String(d.metadata.release_year) : null,
    thumbnail_url: nonEmpty(d.metadata?.poster_url) ?? nonEmpty(d.poster_url),
    page_url: d.page_url,
  }
}

export function TitlePage() {
  const { kind = 'movie' } = useParams()
  const [params] = useSearchParams()
  const navigate = useNavigate()
  const source = params.get('source') ?? ''
  const url = params.get('url') ?? ''
  const [activeTab, setActiveTab] = useState<'episodes' | 'details' | 'notes'>('episodes')

  const q = useQuery({
    queryKey: detailKey(kind, source, url),
    queryFn: () => api.title.detail(kind, source, url),
    enabled: !!url,
  })
  useTitle(q.data?.raw_title)

  const history = useQuery({
    queryKey: [...keys.history, 'title-resume'],
    queryFn: () => api.history.list({ limit: 80 }),
  })

  const itemForLib = q.data ? detailToSavable(q.data) : undefined
  const saved = useLibraryItem(itemForLib?.media_id)
  const saveToLibrary = useSaveToLibrary()

  useEffect(() => {
    if (q.data) {
      setActiveTab(q.data.episodes.length > 0 ? 'episodes' : 'details')
    }
  }, [q.data?.media_id, q.data?.episodes.length])

  if (q.isPending)
    return (
      <div className="title-view">
        <div className="kp-title-hero detail-banner-skeleton skeleton" aria-hidden="true" />
        <div className="kp-container" style={{ paddingBlock: 'var(--s6)' }}>
          <p className="muted" role="status">
            Mengambil detail dari sumber...
          </p>
        </div>
      </div>
    )
  if (q.isError)
    return (
      <div className="page">
        <ErrorState error={q.error} retry={() => void q.refetch()} />
      </div>
    )

  const d = q.data
  const m = d.metadata
  const item = detailToSavable(d)
  const synopsis = cleanSynopsis(m?.overview) ?? cleanSynopsis(d.synopsis)
  const batchOnly = d.batch_packages.length > 0 && !d.episodes.length
  const playable = !batchOnly && (d.episodes.length > 0 || kind !== 'anime')
  const orderedEps = ascending(d.episodes)
  const first = orderedEps[0]
  const resumeHit = history.data?.find((h) => h.media_id === d.media_id && !h.is_completed)
  const resumeEp = resumeHit ? orderedEps.find((e) => e.episode_id === resumeHit.episode_id) : undefined

  const backdropRaw = nonEmpty(m?.backdrop_url)
  const fallbackRaw = nonEmpty(item.thumbnail_url)
  const isThinBanner = !!backdropRaw?.includes('anilistcdn/media/anime/banner/')
  const heroRaw = isThinBanner ? (fallbackRaw ?? backdropRaw) : (backdropRaw ?? fallbackRaw)
  const backdropHd = hdImageUrl(heroRaw, isThinBanner ? 'poster' : backdropRaw ? 'backdrop' : 'poster')
  const typeLabel = TYPE_LABEL[asMediaType(d.category)]

  const directors = (m?.credits ?? []).filter((c) => c.role_type === 'director')

  const infoMap = new Map<string, string>()
  for (const [k, v] of Object.entries(d.scraped_info)) {
    const clean = v.trim()
    if (clean) infoMap.set(k.trim().toLowerCase(), clean)
  }
  const scrapedCountry = infoMap.get('country') ?? infoMap.get('negara') ?? null
  const scrapedDuration = infoMap.get('duration') ?? infoMap.get('durasi') ?? null
  const scrapedDirector = infoMap.get('director') ?? infoMap.get('sutradara') ?? null
  const scrapedGenres = (infoMap.get('genre') ?? infoMap.get('genres') ?? '')
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean)

  const displayGenres = m?.genres.length ? m.genres : scrapedGenres
  const displayDirector = directors.length ? directors.map((x) => x.name).join(', ') : scrapedDirector
  const isSavedLater = !!saved?.is_favorite || saved?.status === 'planned'

  const metaLine = [
    m?.release_year ? String(m.release_year) : infoMap.get('year') ?? null,
    scrapedCountry ?? (m?.studios[0] || null),
    displayGenres.slice(0, 3).join(', ') || null,
    d.episodes.length > 0 ? `${d.episodes.length} Episode` : scrapedDuration ?? typeLabel,
    sourceName(d.source_id, d.page_url),
  ].filter(Boolean) as string[]

  // Detail tambahan terdeduplikasi
  const detailsList: { label: string; value: string }[] = []
  const seenKeys = new Set<string>()
  const NOISE_KEYS = new Set(['posted on', 'posted by', 'by', 'author', 'judul', 'title'])
  const KEY_ALIASES: Record<string, string> = {
    year: 'tahun rilis',
    release: 'tahun rilis',
    rilis: 'tahun rilis',
    'release date': 'tanggal rilis',
    genre: 'genre',
    genres: 'genre',
    rating: 'rating',
    skor: 'rating',
    score: 'rating',
    studio: 'studio',
    studios: 'studio',
    'total episode': 'jumlah episode',
    episodes: 'jumlah episode',
    kategori: 'kategori',
    category: 'kategori',
    tipe: 'format',
    type: 'format',
    director: 'sutradara',
    sutradara: 'sutradara',
    country: 'negara',
    negara: 'negara',
    cast: 'pemeran',
  }
  const pushDetail = (label: string, value: string | number | null | undefined) => {
    if (value === null || value === undefined) return
    const text = String(value).trim()
    if (!text) return
    const norm = label.trim().toLowerCase()
    if (NOISE_KEYS.has(norm)) return
    const canonical = KEY_ALIASES[norm] ?? norm
    if (seenKeys.has(canonical)) return
    seenKeys.add(canonical)
    detailsList.push({ label: label.trim(), value: text })
  }

  pushDetail('Kategori', typeLabel)
  pushDetail('Sumber Scraping', sourceName(d.source_id, d.page_url))
  if (m?.release_year) pushDetail('Tahun Rilis', m.release_year)
  if (m?.rating) pushDetail('Rating', `${m.rating.toLocaleString('id-ID', { maximumFractionDigits: 1 })} / 10`)
  if (d.episodes.length > 0) pushDetail('Jumlah Episode', `${d.episodes.length} episode`)
  else if (batchOnly) pushDetail('Format', `${d.batch_packages.length} paket batch`)
  else pushDetail('Format', 'Film tunggal')
  if (m?.studios.length) pushDetail('Studio', m.studios.join(', '))
  if (displayGenres.length) pushDetail('Genre', displayGenres.join(', '))
  if (displayDirector) pushDetail('Sutradara', displayDirector)
  if (scrapedCountry) pushDetail('Negara', scrapedCountry)
  for (const [k, v] of Object.entries(d.scraped_info)) pushDetail(k, v)

  const ostQuery = m?.clean_title || d.raw_title.replace(/\(\d{4}\)|sub indo/gi, '').trim()
  const showSubtitle = m?.clean_title && m.clean_title.toLowerCase() !== d.raw_title.toLowerCase()

  return (
    <div className="title-view">
      {/* Screen 2: KinoPoisk Full-Bleed Project Screen Hero */}
      <section className="kp-title-hero" aria-label={`Detail ${d.raw_title}`}>
        <div className="kp-title-bg" aria-hidden="true">
          <HeroMediaImg src={backdropHd} fallback={heroRaw} className="kp-title-bg-img" />
          <div className="kp-title-scrim" />
        </div>

        <div className="kp-title-hero-inner">
          {/* Baris atas: Breadcrumb kembali (kiri) + Skor bertumpuk (kanan) persis Screen 2 */}
          <div className="kp-title-toprow">
            <div className="kp-breadcrumb">
              <button type="button" className="kp-back-btn" onClick={() => void navigate(-1)}>
                <ArrowLeft size={16} aria-hidden="true" />
                <span>Kembali</span>
              </button>
              <span className="kp-breadcrumb-title clip">{d.raw_title}</span>
            </div>

            {(m?.rating || saved?.user_rating) && (
              <div className="kp-ratings-stack nums">
                {m?.rating && (
                  <div className="kp-rating-stat">
                    <strong>{m.rating.toLocaleString('id-ID', { maximumFractionDigits: 1 })}</strong>
                    <span>SKOR</span>
                  </div>
                )}
                {saved?.user_rating && (
                  <div className="kp-rating-stat">
                    <strong>{saved.user_rating.toLocaleString('id-ID', { maximumFractionDigits: 1 })}</strong>
                    <span>NILAI SAYA</span>
                  </div>
                )}
              </div>
            )}
          </div>

          {/* Lockup Poster + Judul + Metadata + Sinopsis + Pill CTAs (persis Screen 2) */}
          <div className="kp-title-lockup">
            <div className="kp-title-poster">
              <Art src={item.thumbnail_url} title={d.raw_title} className="tall" eager />
            </div>

            <div className="kp-title-info">
              <h1 className="kp-title-heading">{d.raw_title}</h1>
              {showSubtitle && <p className="kp-title-orig">{m.clean_title}</p>}

              <p className="kp-title-meta nums">
                {metaLine.map((part, idx) => (
                  <span key={`${part}-${idx}`} className="kp-meta-seg">
                    {idx > 0 && <span className="kp-meta-dot" aria-hidden="true">·</span>}
                    {part}
                  </span>
                ))}
              </p>

              {synopsis && <p className="kp-title-synopsis">{synopsis}</p>}

              <div className="kp-title-actions">
                {playable && (
                  <Link
                    className="btn kp-pill-primary"
                    to={watchHref({
                      kind,
                      source: d.source_id,
                      url: d.page_url,
                      mediaId: d.media_id,
                      episodeId: (resumeEp ?? first)?.episode_id,
                    })}
                  >
                    <Play size={15} fill="currentColor" aria-hidden="true" />
                    <span>
                      {resumeEp
                        ? `Lanjutkan (${episodeLabel(resumeEp)})`
                        : first
                          ? 'Tonton sekarang'
                          : 'Putar film'}
                    </span>
                  </Link>
                )}

                {playable && resumeEp && first && resumeEp.episode_id !== first.episode_id && (
                  <Link
                    className="btn kp-pill-outline"
                    to={watchHref({
                      kind,
                      source: d.source_id,
                      url: d.page_url,
                      mediaId: d.media_id,
                      episodeId: first.episode_id,
                    })}
                  >
                    Mulai dari Ep. 1
                  </Link>
                )}

                {m?.trailer_youtube_id && (
                  <a
                    className="kp-hero-ghost-link"
                    href={`https://www.youtube.com/watch?v=${m.trailer_youtube_id}`}
                    target="_blank"
                    rel="noreferrer noopener"
                  >
                    <Film size={15} aria-hidden="true" />
                    <span>Trailer</span>
                  </a>
                )}

                <button
                  type="button"
                  className={`kp-hero-ghost-link ${isSavedLater ? 'is-saved' : ''}`}
                  aria-pressed={isSavedLater}
                  onClick={() =>
                    saveToLibrary(item, {
                      is_favorite: !saved?.is_favorite,
                      status: saved?.status ?? 'planned',
                    })
                  }
                >
                  {isSavedLater ? <Check size={15} aria-hidden="true" /> : <Bookmark size={15} aria-hidden="true" />}
                  <span>{isSavedLater ? 'Di Perpustakaan' : 'Tonton nanti'}</span>
                </button>

                <SaveMenu item={item} className="kp-hero-more-btn" />
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* Body Editorial 1200px (Tabs: Episode / Detail & Pemeran / Catatan Saya) */}
      <div className="kp-container kp-title-body">
        <div className="kp-section-tabs" role="tablist" aria-label="Bagian halaman judul">
          {d.episodes.length > 0 && (
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === 'episodes'}
              className={`kp-section-tab ${activeTab === 'episodes' ? 'is-active' : ''}`}
              onClick={() => setActiveTab('episodes')}
            >
              Episode
            </button>
          )}
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'details'}
            className={`kp-section-tab ${activeTab === 'details' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('details')}
          >
            Detail & Pemeran
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'notes'}
            className={`kp-section-tab ${activeTab === 'notes' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('notes')}
          >
            Catatan & Nilai
          </button>
          <Link
            to={`/search?${new URLSearchParams({ q: ostQuery, scope: 'music' })}`}
            className="kp-ost-link"
          >
            <Disc3 size={15} aria-hidden="true" />
            <span>Cari OST</span>
          </Link>
        </div>

        {activeTab === 'episodes' && d.episodes.length > 0 && (
          <EpisodeCardsGrid
            detail={d}
            kind={kind}
            thumbFallback={backdropRaw ?? item.thumbnail_url ?? null}
          />
        )}

        {activeTab === 'details' && (
          <div className="kp-details-stack">
            {batchOnly && (
              <section className="ms-section" aria-labelledby="batch-heading">
                <header className="ms-section-head">
                  <h2 id="batch-heading">Unduhan Batch</h2>
                </header>
                <p className="muted ms-prose">
                  Tautan dibuka di browser karena sebagian besar berupa arsip atau halaman host.
                </p>
                <div className="stack">
                  {d.batch_packages.map((b, i) => (
                    <div key={`${b.title}-${i}`} className="ms-batch-block">
                      <h3>{b.title}</h3>
                      <LinkGroups groups={b.qualities} />
                    </div>
                  ))}
                </div>
              </section>
            )}

            {!playable && !batchOnly && (
              <Empty title="Belum ada episode">
                <p className="muted">Sumber belum merilis episode untuk judul ini.</p>
              </Empty>
            )}

            {detailsList.length > 0 && (
              <section className="ms-section" aria-labelledby="details-heading">
                <header className="ms-section-head">
                  <h2 id="details-heading">Informasi Lengkap</h2>
                </header>
                <dl className="ms-spec-grid">
                  {detailsList.map((entry) => (
                    <div key={entry.label} className="ms-spec-cell">
                      <dt>{entry.label}</dt>
                      <dd>{entry.value}</dd>
                    </div>
                  ))}
                </dl>
              </section>
            )}

            {!!m?.credits.length && <CastSection credits={m.credits} />}
          </div>
        )}

        {activeTab === 'notes' && <MyRecord key={d.media_id} item={item} />}
      </div>
    </div>
  )
}
