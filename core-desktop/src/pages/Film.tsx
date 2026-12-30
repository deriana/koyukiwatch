import { useQuery } from '@tanstack/react-query'
import { Search } from 'lucide-react'
import { useState } from 'react'
import { Link, Navigate, Route, Routes, useSearchParams } from 'react-router'
import { MediaCard, PagedGrid, Shelf, ShelfSkeleton } from '../components/cards'
import { SourceFilterBar } from '../components/SourceFilter'
import { Button, Empty, ErrorState, Tabs } from '../components/ui'
import { api } from '../lib/api'
import { useTitle } from '../lib/hooks'
import { sourceName } from '../lib/sources'
import { Genres } from './Anime'

const TABS = [
  { to: '/film', label: 'Terbaru', end: true },
  { to: '/film/movies', label: 'Film' },
  { to: '/film/series', label: 'Series' },
  { to: '/film/genres', label: 'Genre' },
]

function Latest({
  source,
  filterText,
  sort,
  onResetSource,
}: {
  source: string
  filterText: string
  sort: 'default' | 'az' | 'za'
  onResetSource: () => void
}) {
  const q = useQuery({
    queryKey: ['film', 'home', source],
    queryFn: () => api.film.home(source),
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
            ? `Tidak ada film cocok dengan "${filterText}"`
            : source === 'all'
              ? 'Sumber film tidak menjawab'
              : `Sumber ${sourceName(source)} belum mengembalikan katalog`
        }
      >
        <p className="muted">
          {needle
            ? 'Coba kata kunci lain atau buka tab Film / Series untuk pencarian lebih lengkap.'
            : source === 'all'
              ? 'Periksa koneksi sumber scraping di halaman Pengaturan.'
              : 'Coba tampilkan semua sumber atau periksa alamat domain di Pengaturan.'}
        </p>
        <div className="row wrap">
          {(source !== 'all' || needle) && <Button onClick={onResetSource}>Reset filter</Button>}
          <Link to="/settings" className="btn btn-secondary">
            Periksa sumber
          </Link>
        </div>
      </Empty>
    )
  return rows.map((r) => (
    <Shelf key={r.row_id} title={r.title}>
      {r.items.map((c, i) => (
        <MediaCard key={`${c.media_id}-${i}`} card={c} />
      ))}
    </Shelf>
  ))
}

export function FilmPage() {
  useTitle('Film & Series')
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
        <h1>Film & Series</h1>
        <Tabs items={tabsWithSource} label="Bagian film" />
      </div>

      <div className="kp-filter-panel">
        <SourceFilterBar
          category="movie"
          value={source}
          onChange={setSource}
          label="Filter sumber film dan series"
        />
        <div className="kp-filter-row">
          <div className="kp-filter-controls">
            <label className="kp-inline-search">
              <Search size={14} aria-hidden="true" />
              <span className="sr-only">Saring judul film atau series</span>
              <input
                type="search"
                placeholder="Saring judul..."
                value={filterText}
                onChange={(e) => setFilterText(e.target.value)}
              />
            </label>
            <label className="kp-sort-select">
              <span className="sr-only">Urutkan katalog</span>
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
          element={<Latest source={source} filterText={filterText} sort={sort} onResetSource={resetAll} />}
        />
        <Route
          path="movies"
          element={
            <PagedGrid
              key={`m-${source}`}
              queryKey={['film', 'movies', source]}
              load={(p) => api.film.movies(p, source)}
              filterText={filterText}
              sort={sort}
            />
          }
        />
        <Route
          path="series"
          element={
            <PagedGrid
              key={`s-${source}`}
              queryKey={['film', 'series', source]}
              load={(p) => api.film.series(p, source)}
              filterText={filterText}
              sort={sort}
            />
          }
        />
        <Route
          path="genres"
          element={
            <Genres
              id="film"
              source={source}
              filterText={filterText}
              sort={sort}
              list={api.film.genres}
              browse={api.film.genre}
            />
          }
        />
        <Route path="*" element={<Navigate to="/film" replace />} />
      </Routes>
    </div>
  )
}
