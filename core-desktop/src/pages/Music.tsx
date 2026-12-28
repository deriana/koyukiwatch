import { useQuery } from '@tanstack/react-query'
import { Link } from 'react-router'
import { SavedCard, Shelf, ShelfSkeleton, TrackList } from '../components/cards'
import { Empty, ErrorState } from '../components/ui'
import { api } from '../lib/api'
import { keys, useLibrary, useTitle } from '../lib/hooks'
import { fromMusic, fromSavable, toSavable } from '../player/PlayerContext'
import { historyToSavable } from './Home'

export function MusicPage() {
  useTitle('Musik')
  const home = useQuery({ queryKey: ['music', 'home'], queryFn: api.music.home })
  const most = useQuery({
    queryKey: [...keys.history, 'most-played'],
    queryFn: () => api.history.list({ media_type: 'music', sort: 'most_played', limit: 8 }),
  })
  const library = useLibrary()
  const liked = library.data?.filter((i) => i.media_type === 'music' && i.is_favorite) ?? []
  const played = most.data?.map(historyToSavable).map(fromSavable) ?? []

  return (
    <div className="page">
      <h1>Musik</h1>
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
        return (
          <Shelf key={s.shelf_id} title={s.title}>
            {items.map((i, n) => (
              <SavedCard key={`${i.media_id}-${n}`} item={i} siblings={items} />
            ))}
          </Shelf>
        )
      })}
      {home.isSuccess && !home.data.shelves.length && (
        <Empty title="Sumber musik tidak menjawab">
          <Link to="/settings/sources" className="btn btn-secondary">
            Periksa sumber
          </Link>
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
