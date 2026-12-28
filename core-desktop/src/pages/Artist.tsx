import { useQuery } from '@tanstack/react-query'
import { useParams } from 'react-router'
import { Shelf, TrackList } from '../components/cards'
import { Art, ErrorState } from '../components/ui'
import { api } from '../lib/api'
import { useTitle } from '../lib/hooks'
import { count } from '../lib/util'
import { fromMusic } from '../player/PlayerContext'

export function ArtistPage() {
  const { name = '' } = useParams()
  const q = useQuery({ queryKey: ['artist', name], queryFn: () => api.music.artist(name) })
  // Top track dari Deezer hanya cuplikan 30 detik, jadi yang diputar adalah hasil dari sumber musik.
  const songs = useQuery({ queryKey: ['music', 'search', name], queryFn: () => api.music.search(name) })
  useTitle(q.data?.name ?? name)

  const a = q.data
  return (
    <div className="page">
      <div className="artist-head">
        <Art src={a?.picture_url} title={name} className="square" eager />
        <div>
          <h1>{a?.name ?? name}</h1>
          {a && (
            <p className="facts nums">
              <span>{count(a.fans_count)} penggemar</span>
              <span>{count(a.albums_count)} album</span>
            </p>
          )}
          {a?.bio && <p className="synopsis">{a.bio}</p>}
          {q.isError && <p className="muted">Profil artis ini tidak ditemukan. Lagunya tetap bisa diputar.</p>}
        </div>
      </div>

      <section>
        <h2 className="section-head">Lagu</h2>
        {songs.isPending && <p className="muted">Mencari lagu...</p>}
        {songs.isError && <ErrorState error={songs.error} retry={() => void songs.refetch()} />}
        {songs.data && (
          <TrackList tracks={songs.data.map(fromMusic)} durations={songs.data.map((t) => t.duration_ms)} />
        )}
      </section>

      {!!a?.albums.length && (
        <Shelf title="Album">
          {a.albums.map((al) => (
            <article key={al.album_id} className="poster">
              <span className="poster-frame">
                <Art src={al.cover_url} title={al.title} className="square" />
              </span>
              <span className="poster-title">{al.title}</span>
              <span className="poster-meta">{al.release_date?.slice(0, 4)}</span>
            </article>
          ))}
        </Shelf>
      )}
    </div>
  )
}
