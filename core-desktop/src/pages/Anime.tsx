import { useQuery } from '@tanstack/react-query'
import { Navigate, Route, Routes, Link, useSearchParams } from 'react-router'
import { MediaCard, PagedGrid, Shelf, ShelfSkeleton } from '../components/cards'
import { Chips, Empty, ErrorState, Tabs } from '../components/ui'
import { api } from '../lib/api'
import { useTitle } from '../lib/hooks'
import type { GenreItem } from '../lib/types'
import { titleHref } from '../lib/util'
import { moreHref } from './Home'

const TABS = [
  { to: '/anime', label: 'Terbaru', end: true },
  { to: '/anime/schedule', label: 'Jadwal rilis' },
  { to: '/anime/ongoing', label: 'Sedang tayang' },
  { to: '/anime/complete', label: 'Tamat' },
  { to: '/anime/batch', label: 'Batch dan BD' },
  { to: '/anime/seasons', label: 'Musim' },
  { to: '/anime/genres', label: 'Genre' },
]

function Latest() {
  const q = useQuery({ queryKey: ['anime', 'home'], queryFn: api.anime.home })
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
      <Empty title="Sumber anime tidak menjawab">
        <Link to="/settings/sources" className="btn btn-secondary">
          Periksa sumber
        </Link>
      </Empty>
    )
  return q.data.rows.map((r) => (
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

function Batch() {
  const [params, setParams] = useSearchParams()
  const type = BATCH.find((b) => b.value === params.get('type'))?.value ?? 'all'
  return (
    <>
      <Chips label="Jenis batch" value={type} options={BATCH} onChange={(t) => setParams({ type: t }, { replace: true })} />
      {/* Daftar BD dan Movie di sumbernya memang satu halaman. */}
      <PagedGrid
        key={type}
        queryKey={['anime', 'batch', type]}
        load={(p) => api.anime.batch(type, p)}
        single={type === 'bd' || type === 'movie'}
      />
    </>
  )
}

function Seasons() {
  const [params, setParams] = useSearchParams()
  const slug = params.get('season')
  const q = useQuery({ queryKey: ['anime', 'seasons'], queryFn: api.anime.seasons })
  if (q.isPending) return <p className="muted">Memuat daftar musim...</p>
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  return (
    <>
      <div className="tag-cloud">
        {q.data.map((s) => (
          <button
            key={s.slug}
            type="button"
            className="chip"
            aria-pressed={s.slug === slug}
            onClick={() => setParams({ season: s.slug })}
          >
            {s.name}
          </button>
        ))}
      </div>
      {slug && (
        <PagedGrid key={slug} queryKey={['anime', 'season', slug]} load={(p) => api.anime.season(slug, p)} />
      )}
    </>
  )
}

/** Dipakai Anime dan Film; keduanya punya bentuk daftar genre yang sama. */
export function Genres({
  id,
  list,
  browse,
}: {
  id: string
  list: () => Promise<GenreItem[]>
  browse: (slug: string, source: string, page: number) => ReturnType<typeof api.anime.genre>
}) {
  const [params, setParams] = useSearchParams()
  const slug = params.get('genre')
  const q = useQuery({ queryKey: [id, 'genres'], queryFn: list })
  if (q.isPending) return <p className="muted">Memuat daftar genre...</p>
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  // Genre yang sama bisa ada di dua sumber; sumber dipilih lewat chip terpisah.
  const sources = [...new Set(q.data.map((g) => g.source_id))]
  const source = params.get('source') ?? sources[0] ?? ''
  const names: Record<string, string> = { src_anime_01: 'Per episode', src_anime_02: 'Batch' }
  return (
    <>
      {sources.length > 1 && (
        <Chips
          label="Sumber genre"
          value={source}
          options={sources.map((s) => ({ value: s, label: names[s] ?? s }))}
          onChange={(s) => setParams({ source: s })}
        />
      )}
      <div className="tag-cloud">
        {q.data
          .filter((g) => g.source_id === source)
          .map((g) => (
            <button
              key={g.slug}
              type="button"
              className="chip"
              aria-pressed={g.slug === slug}
              onClick={() => setParams({ source, genre: g.slug })}
            >
              {g.name}
            </button>
          ))}
      </div>
      {slug && (
        <PagedGrid
          key={`${source}-${slug}`}
          queryKey={[id, 'genre', source, slug]}
          load={(p) => browse(slug, source, p)}
        />
      )}
    </>
  )
}

export function AnimePage() {
  useTitle('Anime')
  return (
    <div className="page">
      <h1>Anime</h1>
      <Tabs items={TABS} label="Bagian anime" />
      <Routes>
        <Route index element={<Latest />} />
        <Route path="schedule" element={<Schedule />} />
        <Route path="ongoing" element={<PagedGrid key="on" queryKey={['anime', 'ongoing']} load={api.anime.ongoing} />} />
        <Route path="complete" element={<PagedGrid key="done" queryKey={['anime', 'complete']} load={api.anime.complete} />} />
        <Route path="batch" element={<Batch />} />
        <Route path="seasons" element={<Seasons />} />
        <Route path="genres" element={<Genres id="anime" list={api.anime.genres} browse={api.anime.genre} />} />
        <Route path="*" element={<Navigate to="/anime" replace />} />
      </Routes>
    </div>
  )
}
