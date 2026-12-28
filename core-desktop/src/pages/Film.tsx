import { useQuery } from '@tanstack/react-query'
import { Link, Navigate, Route, Routes } from 'react-router'
import { MediaCard, PagedGrid, Shelf, ShelfSkeleton } from '../components/cards'
import { Empty, ErrorState, Tabs } from '../components/ui'
import { api } from '../lib/api'
import { useTitle } from '../lib/hooks'
import { Genres } from './Anime'

const TABS = [
  { to: '/film', label: 'Terbaru', end: true },
  { to: '/film/movies', label: 'Film' },
  { to: '/film/series', label: 'Series' },
  { to: '/film/genres', label: 'Genre' },
]

function Latest() {
  const q = useQuery({ queryKey: ['film', 'home'], queryFn: api.film.home })
  if (q.isPending)
    return (
      <>
        <ShelfSkeleton />
        <ShelfSkeleton />
      </>
    )
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  if (!q.data.rows.length)
    return (
      <Empty title="Sumber film tidak menjawab">
        <Link to="/settings/sources" className="btn btn-secondary">
          Periksa sumber
        </Link>
      </Empty>
    )
  return q.data.rows.map((r) => (
    <Shelf key={r.row_id} title={r.title}>
      {r.items.map((c, i) => (
        <MediaCard key={`${c.media_id}-${i}`} card={c} />
      ))}
    </Shelf>
  ))
}

export function FilmPage() {
  useTitle('Film & Series')
  return (
    <div className="page">
      <h1>Film & Series</h1>
      <Tabs items={TABS} label="Bagian film" />
      <Routes>
        <Route index element={<Latest />} />
        <Route path="movies" element={<PagedGrid key="m" single queryKey={['film', 'movies']} load={api.film.movies} />} />
        <Route path="series" element={<PagedGrid key="s" single queryKey={['film', 'series']} load={api.film.series} />} />
        <Route path="genres" element={<Genres id="film" list={api.film.genres} browse={api.film.genre} />} />
        <Route path="*" element={<Navigate to="/film" replace />} />
      </Routes>
    </div>
  )
}
