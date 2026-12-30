import { useQuery } from '@tanstack/react-query'
import { Link, useSearchParams } from 'react-router'
import { SavedCard, Shelf, ShelfSkeleton, TrackList } from '../components/cards'
import { SourceFilterBar } from '../components/SourceFilter'
import { Button, Empty, ErrorState } from '../components/ui'
import { api } from '../lib/api'
import { keys, useLibrary, useTitle } from '../lib/hooks'
import { matchesSourceFilter, normalizeMusicSource, sourceName } from '../lib/sources'
import { fromMusic, fromSavable, toSavable } from '../player/PlayerContext'
import { historyToSavable } from './Home'

export function MusicPage() {
  useTitle('Musik')
  const [params, setParams] = useSearchParams()
  const source = normalizeMusicSource(params.get('source'))

  const setSource = (next: string) => {
    const norm = normalizeMusicSource(next)
    const copy = new URLSearchParams(params)
    if (norm === 'all') copy.delete('source')
    else copy.set('source', norm)
    setParams(copy, { replace: true })
  }

  const home = useQuery({
    queryKey: ['music', 'home', source],
    queryFn: () => api.music.home(source),
  })
  const most = useQuery({
    queryKey: [...keys.history, 'most-played'],
    queryFn: () => api.history.list({ media_type: 'music', sort: 'most_played', limit: 16 }),
  })
  const library = useLibrary()
  const liked = (library.data ?? []).filter(
    (i) => i.media_type === 'music' && i.is_favorite && matchesSourceFilter(i.source_id, source),
  )
  const played = (most.data ?? [])
    .filter((h) => matchesSourceFilter(h.source_id, source))
    .slice(0, 8)
    .map(historyToSavable)
    .map(fromSavable)

  return (
    <div className="page">
      <h1>Musik</h1>
      <SourceFilterBar
        category="music"
        useMusicKeys
        value={source}
        onChange={setSource}
        label="Filter sumber musik"
      />

      {liked.length > 0 && (
        <Shelf title="Lagu favorit" more="/library?type=music">
          {liked.map((i) => (
            <SavedCard key={i.media_id} item={i} siblings={liked} />
          ))}
        </Shelf>
      )}
      {home.isPending && (
        <>
          <ShelfSkeleton square />
          <ShelfSkeleton square />
        </>
      )}
      {home.isError && <ErrorState error={home.error} retry={() => void home.refetch()} />}
      {home.data?.shelves.map((s) => {
        const items = s.items.map(fromMusic).map(toSavable)
        const shelfTitle = s.title.includes(sourceName(s.source))
          ? s.title
          : `${s.title} (${sourceName(s.source)})`
        return (
          <Shelf key={s.shelf_id} title={shelfTitle}>
            {items.map((i, n) => (
              <SavedCard key={`${i.media_id}-${n}`} item={i} siblings={items} />
            ))}
          </Shelf>
        )
      })}
      {home.isSuccess && !home.data.shelves.length && (
        <Empty
          title={
            source === 'all'
              ? 'Sumber musik tidak menjawab'
              : `Tidak ada daftar lagu dari ${sourceName(source)}`
          }
        >
          <p className="muted">
            {source === 'all'
              ? 'Periksa status YouTube Music dan SoundCloud di Pengaturan.'
              : 'Coba tampilkan semua sumber musik atau periksa koneksi di Pengaturan.'}
          </p>
          <div className="row wrap">
            {source !== 'all' && <Button onClick={() => setSource('all')}>Tampilkan semua sumber</Button>}
            <Link to="/settings" className="btn btn-secondary">
              Periksa sumber
            </Link>
          </div>
        </Empty>
      )}
      {played.length > 0 && (
        <section>
          <h2 className="section-head">Paling sering diputar</h2>
          <TrackList tracks={played} />
        </section>
      )}
    </div>
  )
}
