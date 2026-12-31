import { useQuery } from '@tanstack/react-query'
import { FolderHeart, Play, Plus, Search, Trash2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import { Link, NavLink, Navigate, useParams, useSearchParams } from 'react-router'
import { GridSkeleton, SavedCard } from '../components/cards'
import { CollectionDialog, STATUS_LABEL } from '../components/SaveMenu'
import { Art, Button, Chips, Confirm, Empty, ErrorState, IconButton, Progress } from '../components/ui'
import { api } from '../lib/api'
import { keys, useAction, useDownloads, useLibrary, useTitle } from '../lib/hooks'
import type { DownloadJob, WatchHistoryItem } from '../lib/types'
import { matchesSourceFilter, sourceName } from '../lib/sources'
import { bytes, clock, dateOf, downloadLabels, hdImageUrl, itemHref, labelKey, TYPE_LABEL, watchHref } from '../lib/util'
import { fromSavable, usePlayer } from '../player/PlayerContext'
import { HeroMediaImg, historyHref, historyToSavable } from './Home'

const TABS = [
  { to: '/library', label: 'Favorit & Status', end: true },
  { to: '/library/collections', label: 'Koleksi' },
  { to: '/library/history', label: 'Riwayat' },
  { to: '/library/downloads', label: 'Unduhan' },
]

const TYPES = [
  { value: 'all', label: 'Semua jenis' },
  { value: 'anime', label: 'Anime' },
  { value: 'movie', label: 'Film' },
  { value: 'series', label: 'Series' },
  { value: 'music', label: 'Musik' },
  { value: 'local', label: 'Lokal' },
] as const
const typeOf = (v: string | null) => TYPES.find((t) => t.value === v)?.value ?? 'all'

const KIND_LABEL: Record<string, string> = {
  mixed: 'Campuran',
  music: 'Musik',
  film: 'Film & Series',
  anime: 'Anime',
}

function Collections() {
  const [creating, setCreating] = useState(false)
  const q = useQuery({ queryKey: keys.collections, queryFn: api.collections.list })

  if (q.isPending) return <p className="muted" role="status">Memuat koleksi...</p>
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />

  return (
    <>
      <div className="row wrap">
        <p className="muted grow measure">
          Kelompokkan anime, film, series, dan lagu dalam daftar buatan sendiri.
        </p>
        <Button variant="primary" icon={Plus} onClick={() => setCreating(true)}>
          Koleksi baru
        </Button>
      </div>
      {!q.data.length ? (
        <Empty title="Belum ada koleksi">
          <p className="muted">Buat koleksi pertama Anda untuk mengelompokkan tontonan dan lagu favorit.</p>
          <Button variant="primary" icon={Plus} onClick={() => setCreating(true)}>
            Buat koleksi
          </Button>
        </Empty>
      ) : (
        <ul className="collection-cards">
          {q.data.map((c) => (
            <li key={c.collection_id}>
              <Link to={`/library/collection/${c.collection_id}`} className="collection-card">
                <span className="collection-card-icon" aria-hidden="true">
                  <FolderHeart size={20} />
                </span>
                <span className="grow">
                  <span className="strong block clip">{c.name}</span>
                  <span className="small muted block clip">
                    {KIND_LABEL[c.kind] ?? c.kind} · {c.item_count} item
                  </span>
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
      {creating && <CollectionDialog onClose={() => setCreating(false)} />}
    </>
  )
}

function Saved() {
  const [params, setParams] = useSearchParams()
  const type = typeOf(params.get('type'))
  const status = params.get('status') ?? 'favorite'
  const source = params.get('source') ?? 'all'
  const [query, setQuery] = useState('')
  const [sort, setSort] = useState<'recent' | 'rating' | 'az'>('recent')

  const q = useLibrary()
  const set = (next: Record<string, string>) => {
    const merged = { ...Object.fromEntries(params), ...next }
    if (merged.source === 'all') delete merged.source
    setParams(merged, { replace: true })
  }

  if (q.isPending) return <GridSkeleton />
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />

  const statusAndTypeItems = q.data.filter(
    (i) => (type === 'all' || i.media_type === type) && (status === 'favorite' ? i.is_favorite : i.status === status),
  )
  const distinctSources = [...new Set(statusAndTypeItems.map((i) => i.source_id).filter(Boolean))]
  const sourceOptions = [
    { value: 'all', label: 'Semua sumber' },
    ...distinctSources.map((s) => ({ value: s, label: sourceName(s) })),
  ]
  const activeSource = sourceOptions.some((o) => o.value === source) ? source : 'all'
  const needle = query.trim().toLowerCase()
  let items = statusAndTypeItems
    .filter((i) => matchesSourceFilter(i.source_id, activeSource))
    .filter((i) => !needle || i.title.toLowerCase().includes(needle))

  if (sort === 'rating') {
    items = items.toSorted((a, b) => (b.user_rating ?? 0) - (a.user_rating ?? 0))
  } else if (sort === 'az') {
    items = items.toSorted((a, b) => a.title.localeCompare(b.title, 'id'))
  }

  return (
    <>
      <div className="kp-filter-panel">
        <div className="kp-filter-row">
          <Chips
            label="Status"
            value={status}
            options={[
              { value: 'favorite', label: 'Favorit' },
              ...Object.entries(STATUS_LABEL).map(([value, label]) => ({ value, label })),
            ]}
            onChange={(s) => set({ status: s })}
          />
          <div className="kp-filter-controls">
            <label className="kp-inline-search">
              <Search size={14} aria-hidden="true" />
              <span className="sr-only">Cari di perpustakaan</span>
              <input
                type="search"
                placeholder="Saring judul..."
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </label>
            <label className="kp-sort-select">
              <span className="sr-only">Urutkan pustaka</span>
              <select
                className="input kp-select-sm"
                value={sort}
                onChange={(e) => setSort(e.target.value as 'recent' | 'rating' | 'az')}
              >
                <option value="recent">Terbaru diubah</option>
                <option value="rating">Nilai tertinggi</option>
                <option value="az">Judul A - Z</option>
              </select>
            </label>
          </div>
        </div>
        <div className="kp-filter-row">
          <Chips label="Jenis" value={type} options={TYPES} onChange={(t) => set({ type: t })} />
          {distinctSources.length > 1 && (
            <Chips
              label="Filter sumber"
              value={activeSource}
              options={sourceOptions}
              onChange={(s) => set({ source: s })}
            />
          )}
        </div>
      </div>

      {items.length ? (
        <div className="grid">
          {items.map((i) => (
            <SavedCard
              key={i.media_id}
              item={i}
              siblings={items}
              badge={i.user_rating ? `${i.user_rating.toLocaleString('id-ID')}/10` : null}
            />
          ))}
        </div>
      ) : (
        <Empty title={needle ? `Tidak ada judul cocok dengan "${query}"` : 'Belum ada isinya'}>
          <p className="muted">
            {needle ? 'Coba kata kunci lain.' : 'Tekan tombol simpan atau pilih status dari menu di setiap judul.'}
          </p>
        </Empty>
      )}
    </>
  )
}

function HistoryRow({ h, songs }: { h: WatchHistoryItem; songs: WatchHistoryItem[] }) {
  const { playList } = usePlayer()
  const remove = useAction(() => api.history.remove(h.media_id, h.episode_id), { refresh: [keys.history, keys.home] })
  const s = historyToSavable(h)
  const inner = (
    <>
      <span className="row-art">
        <Art src={h.thumbnail_url} title={s.title} />
      </span>
      <span className="grow">
        <span className="clip block strong">{s.title}</span>
        <span className="small muted">
          {[sourceName(h.source_id), s.subtitle ?? TYPE_LABEL[h.media_type]].filter(Boolean).join(' · ')}
        </span>
      </span>
    </>
  )
  return (
    <li className="row">
      {h.media_type === 'music' ? (
        <button
          type="button"
          className="row grow row-link"
          onClick={() => playList(songs.map(historyToSavable).map(fromSavable), songs.indexOf(h))}
        >
          {inner}
        </button>
      ) : (
        <Link to={historyHref(h)} className="row grow row-link">
          {inner}
        </Link>
      )}
      <span className="history-progress small muted nums">
        {h.is_completed || h.media_type === 'music' ? (
          h.media_type === 'music' ? 'Didengar' : 'Selesai'
        ) : h.duration_ms > 0 ? (
          <>
            {clock(h.last_position_ms / 1000)} dari {clock(h.duration_ms / 1000)}
            <Progress value={h.last_position_ms / h.duration_ms} label="Progres" />
          </>
        ) : (
          'Dibuka'
        )}
      </span>
      <span className="small muted history-date">{dateOf(h.updated_at)}</span>
      <IconButton icon={Trash2} size={17} label={`Hapus ${s.title} dari riwayat`} onClick={() => remove.mutate(undefined)} />
    </li>
  )
}

function HistoryList() {
  const [params, setParams] = useSearchParams()
  const type = typeOf(params.get('type'))
  const source = params.get('source') ?? 'all'
  const [asking, setAsking] = useState(false)
  const q = useQuery({
    queryKey: [...keys.history, 'list', type],
    queryFn: () => api.history.list({ media_type: type === 'all' ? undefined : type, limit: 200 }),
  })
  const clear = useAction(() => api.history.clear(type === 'all' ? undefined : type), {
    refresh: [keys.history, keys.home],
    done: 'Riwayat dibersihkan',
  })
  const distinctSources = [...new Set((q.data ?? []).map((h) => h.source_id).filter(Boolean))]
  const sourceOptions = [
    { value: 'all', label: 'Semua sumber' },
    ...distinctSources.map((s) => ({ value: s, label: sourceName(s) })),
  ]
  const activeSource = sourceOptions.some((o) => o.value === source) ? source : 'all'
  const visibleHistory = (q.data ?? []).filter((h) => matchesSourceFilter(h.source_id, activeSource))
  const updateFilter = (nextType: string, nextSource: string) => {
    const out: Record<string, string> = {}
    if (nextType !== 'all') out.type = nextType
    if (nextSource !== 'all') out.source = nextSource
    setParams(out, { replace: true })
  }
  const label = TYPES.find((t) => t.value === type)!.label.toLowerCase()
  return (
    <>
      <div className="kp-filter-panel">
        <div className="kp-filter-row">
          <Chips label="Jenis" value={type} options={TYPES} onChange={(t) => updateFilter(t, 'all')} />
          <span className="grow" />
          {!!q.data?.length && (
            <Button icon={Trash2} onClick={() => setAsking(true)}>
              Bersihkan
            </Button>
          )}
        </div>
        {distinctSources.length > 1 && (
          <Chips
            label="Filter sumber riwayat"
            value={activeSource}
            options={sourceOptions}
            onChange={(s) => updateFilter(type, s)}
          />
        )}
      </div>
      {q.isPending ? (
        <p className="muted" role="status">Memuat riwayat...</p>
      ) : q.isError ? (
        <ErrorState error={q.error} retry={() => void q.refetch()} />
      ) : !visibleHistory.length ? (
        <Empty title="Riwayat masih kosong">
          <p className="muted">Setiap video atau lagu yang diputar akan tercatat di sini.</p>
        </Empty>
      ) : (
        <ol className="rows">
          {visibleHistory.map((h) => (
            <HistoryRow
              key={`${h.media_id}|${h.episode_id}`}
              h={h}
              songs={visibleHistory.filter((x) => x.media_type === 'music')}
            />
          ))}
        </ol>
      )}
      {asking && (
        <Confirm
          title="Bersihkan riwayat?"
          body={`Seluruh riwayat ${type === 'all' ? 'semua jenis' : label} akan dihapus dan tidak bisa dikembalikan.`}
          action="Bersihkan"
          onClose={() => setAsking(false)}
          onConfirm={() => {
            clear.mutate(undefined)
            setAsking(false)
          }}
        />
      )}
    </>
  )
}

const JOB_STATUS: Record<DownloadJob['status'], string> = {
  queued: 'Menunggu giliran',
  downloading: 'Mengunduh',
  completed: 'Siap diputar offline',
  failed: 'Gagal',
}

function Downloads() {
  const q = useDownloads()
  const [asking, setAsking] = useState<DownloadJob | null>(null)
  const remove = useAction((id: string) => api.downloads.remove(id), {
    refresh: [keys.downloads, keys.storage],
    done: 'Unduhan dihapus',
  })
  const labels = downloadLabels()
  if (q.isPending) return <p className="muted" role="status">Memuat unduhan...</p>
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  if (!q.data.length)
    return (
      <Empty title="Belum ada unduhan">
        <p className="muted">Buka episode yang memiliki stream langsung, lalu tekan tombol Unduh.</p>
      </Empty>
    )
  return (
    <>
      <ol className="rows">
        {q.data.map((d) => {
          const label = labels[labelKey(d.media_id, d.episode_id)]
          const title = label ? `${label.title}${label.episode ? `, ${label.episode}` : ''}` : d.media_id
          const ratio = d.file_size_bytes ? d.downloaded_bytes / d.file_size_bytes : d.status === 'completed' ? 1 : 0
          return (
            <li key={d.download_id} className="row">
              {label && (
                <span className="row-art">
                  <Art src={label.thumbnail_url} title={label.title} />
                </span>
              )}
              <div className="grow">
                <span className="clip block strong">{title}</span>
                <span className="small muted nums">
                  {JOB_STATUS[d.status] ?? d.status}
                  {d.file_size_bytes
                    ? ` · ${bytes(d.downloaded_bytes)} dari ${bytes(d.file_size_bytes)}`
                    : d.downloaded_bytes > 0
                      ? ` · ${bytes(d.downloaded_bytes)}`
                      : ''}
                </span>
                {(d.status === 'downloading' || d.status === 'queued') && (
                  <Progress value={ratio} label={`Unduhan ${title}`} />
                )}
              </div>
              {d.status === 'completed' && label && (
                <Link
                  className="btn kp-pill-primary btn-sm"
                  to={watchHref({
                    kind: label.media_type,
                    source: label.source_id,
                    url: label.page_url,
                    mediaId: d.media_id,
                    episodeId: d.episode_id,
                  })}
                >
                  <Play size={14} fill="currentColor" aria-hidden="true" />
                  Putar
                </Link>
              )}
              <IconButton icon={Trash2} size={17} label={`Hapus unduhan ${title}`} onClick={() => setAsking(d)} />
            </li>
          )
        })}
      </ol>
      {asking && (
        <Confirm
          title="Hapus unduhan ini?"
          body="Berkas video offline di disk juga akan ikut dihapus."
          action="Hapus"
          onClose={() => setAsking(null)}
          onConfirm={() => {
            remove.mutate(asking.download_id)
            setAsking(null)
          }}
        />
      )}
    </>
  )
}

export function LibraryPage() {
  const { section } = useParams()
  const library = useLibrary()
  const history = useQuery({ queryKey: [...keys.history, 'hero'], queryFn: () => api.history.list({ limit: 12 }) })

  useTitle(
    section === 'collections'
      ? 'Koleksi'
      : section === 'history'
        ? 'Riwayat'
        : section === 'downloads'
          ? 'Unduhan'
          : 'Perpustakaan',
  )

  const featured = useMemo(() => {
    const activeWatch = history.data?.find((h) => h.media_type !== 'music' && !h.is_completed)
    if (activeWatch) {
      return {
        title: activeWatch.title,
        meta: `${TYPE_LABEL[activeWatch.media_type]} · ${sourceName(activeWatch.source_id)}`,
        desc:
          activeWatch.duration_ms > 0
            ? `Lanjutkan dari ${clock(activeWatch.last_position_ms / 1000)} / ${clock(activeWatch.duration_ms / 1000)}.`
            : 'Lanjutkan tontonan terakhir Anda di KoyukiWatch.',
        image: activeWatch.thumbnail_url,
        href: historyHref(activeWatch),
        cta: 'Lanjutkan menonton',
      }
    }
    const fav = library.data?.find((i) => i.is_favorite && i.media_type !== 'music') ?? library.data?.[0]
    if (fav) {
      return {
        title: fav.title,
        meta: [TYPE_LABEL[fav.media_type], fav.subtitle, sourceName(fav.source_id)].filter(Boolean).join(' · '),
        desc: fav.notes || 'Tersimpan di perpustakaan pribadi Anda.',
        image: fav.thumbnail_url,
        href: itemHref(fav) ?? '/library',
        cta: 'Buka judul',
      }
    }
    return null
  }, [history.data, library.data])

  if (section && section !== 'collections' && section !== 'history' && section !== 'downloads')
    return <Navigate to="/library" replace />

  const heroImg = hdImageUrl(featured?.image, 'backdrop')

  return (
    <div className="library-view">
      {/* Screen 4: KinoPoisk Atmospheric Library Hero + Centered Segmented Pill Tabs */}
      <section className="kp-library-hero" aria-label="Perpustakaan pribadi">
        <div className="kp-title-bg" aria-hidden="true">
          <HeroMediaImg src={heroImg} fallback={featured?.image ?? null} className="kp-title-bg-img" />
          <div className="kp-library-scrim" />
        </div>

        <div className="kp-library-hero-inner">
          <nav className="kp-segment-pills" aria-label="Bagian perpustakaan">
            {TABS.map((t) => (
              <NavLink key={t.to} to={t.to} end={t.end} className="kp-segment-pill">
                {t.label}
              </NavLink>
            ))}
          </nav>

          <div className="kp-library-copy">
            <h1>{featured ? featured.title : 'Perpustakaan Saya'}</h1>
            <p className="kp-hero-meta">
              {featured
                ? featured.meta
                : `${library.data?.length ?? 0} judul tersimpan · Koleksi, riwayat, dan unduhan offline`}
            </p>
            <p className="kp-hero-desc">
              {featured
                ? featured.desc
                : 'Simpan film, serial, anime, dan musik favorit agar mudah ditemukan dan dilanjutkan kapan saja.'}
            </p>
            {featured && (
              <div className="kp-hero-actions">
                <Link to={featured.href} className="btn kp-pill-primary">
                  <Play size={15} fill="currentColor" aria-hidden="true" />
                  <span>{featured.cta}</span>
                </Link>
              </div>
            )}
          </div>
        </div>
      </section>

      <div className="kp-container kp-library-body">
        {section === 'collections' ? (
          <Collections />
        ) : section === 'history' ? (
          <HistoryList />
        ) : section === 'downloads' ? (
          <Downloads />
        ) : (
          <Saved />
        )}
      </div>
    </div>
  )
}
