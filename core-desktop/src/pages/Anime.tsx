import { useQuery } from '@tanstack/react-query'
import { Search } from 'lucide-react'
import { useState } from 'react'
import { Link, Navigate, Route, Routes, useSearchParams } from 'react-router'
import { MediaCard, PagedGrid, Shelf, ShelfSkeleton } from '../components/cards'
import { SourceFilterBar } from '../components/SourceFilter'
import { Button, Chips, Empty, ErrorState, Tabs } from '../components/ui'
import { api } from '../lib/api'
import { keys, useTitle } from '../lib/hooks'
import { sourceName } from '../lib/sources'
import type { GenreItem } from '../lib/types'
import { titleHref } from '../lib/util'
import { moreHref } from './Home'

const TABS = [
  { to: '/anime', label: 'Terbaru', end: true },
  { to: '/anime/schedule', label: 'Jadwal rilis' },
  { to: '/anime/ongoing', label: 'Sedang tayang' },
  { to: '/anime/complete', label: 'Tamat' },
  { to: '/anime/batch', label: 'Batch & BD' },
  { to: '/anime/seasons', label: 'Musim' },
  { to: '/anime/genres', label: 'Genre' },
]

function SourceExclusiveGuard({
  selectedSource,
  requiredSource,
  sectionLabel,
  altHref,
  altLabel,
  onReset,
  children,
}: {
  selectedSource: string
  requiredSource: string
  sectionLabel: string
  altHref: string
  altLabel: string
  onReset: () => void
  children: React.ReactNode
}) {
  if (selectedSource === 'all' || selectedSource === requiredSource) {
    return <>{children}</>
  }
  return (
    <Empty title={`${sectionLabel} disediakan oleh ${sourceName(requiredSource)}`}>
      <p className="muted">
        Filter aktif saat ini adalah <strong>{sourceName(selectedSource)}</strong>. Ubah filter ke Semua sumber atau
        buka bagian yang tersedia untuk {sourceName(selectedSource)}.
      </p>
      <div className="row wrap">
        <Button variant="primary" onClick={onReset}>
          Tampilkan semua sumber
        </Button>
        <Link to={altHref} className="btn btn-secondary">
          {altLabel}
        </Link>
      </div>
    </Empty>
  )
}

function Latest({
  source,
  filterText,
  sort,
  onReset,
}: {
  source: string
  filterText: string
  sort: 'default' | 'az' | 'za'
  onReset: () => void
}) {
  const q = useQuery({
    queryKey: ['anime', 'home', source],
    queryFn: () => api.anime.home(source),
  })
  if (q.isPending)
    return (
      <>
        <ShelfSkeleton />
        <ShelfSkeleton />
      </>
    )
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />

  const needle = filterText.trim().toLowerCase()
  const rows = q.data.rows
    .map((r) => {
      let items = needle ? r.items.filter((c) => c.raw_title.toLowerCase().includes(needle)) : r.items
      if (sort === 'az') items = items.toSorted((a, b) => a.raw_title.localeCompare(b.raw_title, 'id'))
      else if (sort === 'za') items = items.toSorted((a, b) => b.raw_title.localeCompare(a.raw_title, 'id'))
      return { ...r, items }
    })
    .filter((r) => r.items.length > 0)

  if (!rows.length)
    return (
      <Empty
        title={
          needle
            ? `Tidak ada anime cocok dengan "${filterText}"`
            : source === 'all'
              ? 'Sumber anime tidak menjawab'
              : `Sumber ${sourceName(source)} tidak mengembalikan katalog`
        }
      >
        <div className="row wrap">
          {(source !== 'all' || needle) && <Button onClick={onReset}>Reset filter</Button>}
          <Link to="/settings" className="btn btn-secondary">
            Periksa sumber
          </Link>
        </div>
      </Empty>
    )
  return rows.map((r) => (
    <Shelf key={r.row_id} title={r.title} more={moreHref(r.row_id)}>
      {r.items.map((c, i) => (
        <MediaCard key={`${c.media_id}-${i}`} card={c} />
      ))}
    </Shelf>
  ))
}

function Schedule() {
  const q = useQuery({ queryKey: ['anime', 'schedule'], queryFn: api.anime.schedule })
  if (q.isPending) return <div className="schedule skeleton schedule-skeleton" aria-hidden="true" />
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  const today = new Date().toLocaleDateString('id-ID', { weekday: 'long' }).toLowerCase().replace("'", '')
  return (
    <div className="schedule">
      {q.data.map((d) => {
        const isToday = d.day.toLowerCase().replace("'", '') === today
        return (
          <section key={d.day} className={isToday ? 'is-today' : ''}>
            <h2>
              {d.day}
              {isToday && <span className="today">Hari ini</span>}
            </h2>
            <ul>
              {d.items.map((i) => (
                <li key={i.page_url}>
                  <Link to={titleHref('anime', i.source_id, i.page_url)} className="link">
                    {i.title}
                  </Link>
                </li>
              ))}
            </ul>
          </section>
        )
      })}
    </div>
  )
}

const BATCH = [
  { value: 'all', label: 'Semua' },
  { value: 'bd', label: 'BD' },
  { value: 'movie', label: 'Movie' },
  { value: 'ova', label: 'OVA' },
  { value: 'ona', label: 'ONA' },
  { value: 'special', label: 'Special' },
] as const

function Batch({ filterText, sort }: { filterText: string; sort: 'default' | 'az' | 'za' }) {
  const [params, setParams] = useSearchParams()
  const type = BATCH.find((b) => b.value === params.get('type'))?.value ?? 'all'
  const updateType = (t: string) => {
    const next = new URLSearchParams(params)
    next.set('type', t)
    setParams(next, { replace: true })
  }
  return (
    <>
      <Chips label="Jenis batch" value={type} options={BATCH} onChange={updateType} />
      <PagedGrid
        key={type}
        queryKey={['anime', 'batch', type]}
        load={(p) => api.anime.batch(type, p)}
        single={type === 'bd' || type === 'movie'}
        filterText={filterText}
        sort={sort}
      />
    </>
  )
}

function Seasons({ filterText, sort }: { filterText: string; sort: 'default' | 'az' | 'za' }) {
  const [params, setParams] = useSearchParams()
  const slug = params.get('season')
  const q = useQuery({ queryKey: ['anime', 'seasons'], queryFn: api.anime.seasons })
  if (q.isPending) return <p className="muted">Memuat daftar musim...</p>
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  const pickSeason = (s: string) => {
    const next = new URLSearchParams(params)
    next.set('season', s)
    setParams(next)
  }
  return (
    <>
      <div className="tag-cloud">
        {q.data.map((s) => (
          <button
            key={s.slug}
            type="button"
            className="chip"
            aria-pressed={s.slug === slug}
            onClick={() => pickSeason(s.slug)}
          >
            {s.name}
          </button>
        ))}
      </div>
      {slug && (
        <PagedGrid
          key={slug}
          queryKey={['anime', 'season', slug]}
          load={(p) => api.anime.season(slug, p)}
          filterText={filterText}
          sort={sort}
        />
      )}
    </>
  )
}

/** Dipakai Anime dan Film; mendukung filter sumber spesifik maupun gabungan Semua sumber. */
export function Genres({
  id,
  source = 'all',
  filterText = '',
  sort = 'default',
  list,
  browse,
}: {
  id: string
  source?: string
  filterText?: string
  sort?: 'default' | 'az' | 'za'
  list: () => Promise<GenreItem[]>
  browse: (slug: string, source: string, page: number) => ReturnType<typeof api.anime.genre>
}) {
  const [params, setParams] = useSearchParams()
  const slug = params.get('genre')
  const q = useQuery({ queryKey: [id, 'genres'], queryFn: list })
  const srcQ = useQuery({ queryKey: keys.sources, queryFn: api.sources.list })
  if (q.isPending) return <p className="muted" role="status">Memuat daftar genre...</p>
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />

  const disabledIds = new Set((srcQ.data ?? []).filter((s) => !s.is_enabled).map((s) => s.source_id))
  const accessibleGenres = q.data.filter((g) => !disabledIds.has(g.source_id))
  const filteredBySource =
    source === 'all' ? accessibleGenres : accessibleGenres.filter((g) => g.source_id === source)

  const seenSlugs = new Set<string>()
  const visibleGenres: GenreItem[] = []
  for (const g of filteredBySource) {
    if (!seenSlugs.has(g.slug)) {
      seenSlugs.add(g.slug)
      visibleGenres.push(g)
    }
  }

  const pickGenre = (genreSlug: string) => {
    const next = new URLSearchParams(params)
    next.set('genre', genreSlug)
    setParams(next)
  }

  return (
    <>
      {!visibleGenres.length ? (
        <Empty title="Daftar genre kosong">
          <p className="muted">Sumber yang dipilih belum mengembalikan daftar genre.</p>
        </Empty>
      ) : (
        <div className="tag-cloud" role="group" aria-label="Pilih genre">
          {visibleGenres.map((g) => (
            <button
              key={`${g.slug}-${g.source_id}`}
              type="button"
              className="chip"
              aria-pressed={g.slug === slug}
              onClick={() => pickGenre(g.slug)}
            >
              {g.name}
            </button>
          ))}
        </div>
      )}
      {slug && (
        <PagedGrid
          key={`${source}-${slug}`}
          queryKey={[id, 'genre', source, slug]}
          load={(p) => browse(slug, source, p)}
          filterText={filterText}
          sort={sort}
        />
      )}
    </>
  )
}

export function AnimePage() {
  useTitle('Anime')
  const [params, setParams] = useSearchParams()
  const source = params.get('source') || 'all'
  const [filterText, setFilterText] = useState('')
  const [sort, setSort] = useState<'default' | 'az' | 'za'>('default')

  const setSource = (next: string) => {
    const copy = new URLSearchParams(params)
    if (next === 'all') copy.delete('source')
    else copy.set('source', next)
    setParams(copy, { replace: true })
  }

  const resetAll = () => {
    setSource('all')
    setFilterText('')
    setSort('default')
  }

  const qs = source !== 'all' ? `?source=${encodeURIComponent(source)}` : ''
  const tabsWithSource = TABS.map((t) => ({ ...t, to: `${t.to}${qs}` }))
  const hasFilter = source !== 'all' || filterText.trim() !== '' || sort !== 'default'

  return (
    <div className="page">
      <div className="kp-page-head">
        <h1>Anime</h1>
        <Tabs items={tabsWithSource} label="Bagian anime" />
      </div>

      <div className="kp-filter-panel">
        <SourceFilterBar category="anime" value={source} onChange={setSource} label="Filter sumber anime" />
        <div className="kp-filter-row">
          <div className="kp-filter-controls">
            <label className="kp-inline-search">
              <Search size={14} aria-hidden="true" />
              <span className="sr-only">Saring judul anime</span>
              <input
                type="search"
                placeholder="Saring judul anime..."
                value={filterText}
                onChange={(e) => setFilterText(e.target.value)}
              />
            </label>
            <label className="kp-sort-select">
              <span className="sr-only">Urutkan katalog anime</span>
              <select
                className="input kp-select-sm"
                value={sort}
                onChange={(e) => setSort(e.target.value as 'default' | 'az' | 'za')}
              >
                <option value="default">Urutan bawaan</option>
                <option value="az">Judul A - Z</option>
                <option value="za">Judul Z - A</option>
              </select>
            </label>
            {hasFilter && (
              <button type="button" className="kp-reset-link" onClick={resetAll}>
                Reset filter
              </button>
            )}
          </div>
        </div>
      </div>

      <Routes>
        <Route
          index
          element={<Latest source={source} filterText={filterText} sort={sort} onReset={resetAll} />}
        />
        <Route
          path="schedule"
          element={
            <SourceExclusiveGuard
              selectedSource={source}
              requiredSource="src_anime_01"
              sectionLabel="Jadwal rilis"
              altHref={`/anime/batch?source=src_anime_02`}
              altLabel="Buka Batch & BD Kusonime"
              onReset={resetAll}
            >
              <Schedule />
            </SourceExclusiveGuard>
          }
        />
        <Route
          path="ongoing"
          element={
            <SourceExclusiveGuard
              selectedSource={source}
              requiredSource="src_anime_01"
              sectionLabel="Daftar sedang tayang"
              altHref={`/anime/batch?source=src_anime_02`}
              altLabel="Buka Batch & BD Kusonime"
              onReset={resetAll}
            >
              <PagedGrid
                key="on"
                queryKey={['anime', 'ongoing']}
                load={api.anime.ongoing}
                filterText={filterText}
                sort={sort}
              />
            </SourceExclusiveGuard>
          }
        />
        <Route
          path="complete"
          element={
            <SourceExclusiveGuard
              selectedSource={source}
              requiredSource="src_anime_01"
              sectionLabel="Daftar anime tamat per episode"
              altHref={`/anime/batch?source=src_anime_02`}
              altLabel="Buka Batch & BD Kusonime"
              onReset={resetAll}
            >
              <PagedGrid
                key="done"
                queryKey={['anime', 'complete']}
                load={api.anime.complete}
                filterText={filterText}
                sort={sort}
              />
            </SourceExclusiveGuard>
          }
        />
        <Route
          path="batch"
          element={
            <SourceExclusiveGuard
              selectedSource={source}
              requiredSource="src_anime_02"
              sectionLabel="Daftar Batch dan BD"
              altHref={`/anime/ongoing?source=src_anime_01`}
              altLabel="Buka Ongoing Otakudesu"
              onReset={resetAll}
            >
              <Batch filterText={filterText} sort={sort} />
            </SourceExclusiveGuard>
          }
        />
        <Route
          path="seasons"
          element={
            <SourceExclusiveGuard
              selectedSource={source}
              requiredSource="src_anime_02"
              sectionLabel="Arsip musim anime"
              altHref={`/anime/ongoing?source=src_anime_01`}
              altLabel="Buka Ongoing Otakudesu"
              onReset={resetAll}
            >
              <Seasons filterText={filterText} sort={sort} />
            </SourceExclusiveGuard>
          }
        />
        <Route
          path="genres"
          element={
            <Genres
              id="anime"
              source={source}
              filterText={filterText}
              sort={sort}
              list={api.anime.genres}
              browse={api.anime.genre}
            />
          }
        />
        <Route path="*" element={<Navigate to="/anime" replace />} />
      </Routes>
    </div>
  )
}
