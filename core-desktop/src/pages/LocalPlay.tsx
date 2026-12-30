import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft } from 'lucide-react'
import { useCallback, useState } from 'react'
import { useNavigate, useParams } from 'react-router'
import { FavoriteButton, SaveMenu } from '../components/SaveMenu'
import { Button, ErrorState } from '../components/ui'
import { api } from '../lib/api'
import { keys, useTitle } from '../lib/hooks'
import { localToSavable, SINGLE_EPISODE } from '../lib/util'
import { VideoPlayer } from '../player/VideoPlayer'

export function LocalPlayPage() {
  const { id = '' } = useParams()
  const navigate = useNavigate()
  const client = useQueryClient()
  const [failed, setFailed] = useState(false)
  const media = useQuery({ queryKey: [...keys.media, id], queryFn: () => api.local.get(id) })
  const target = useQuery({
    queryKey: [...keys.local, 'resolve', id],
    queryFn: () => api.playback.resolve(id, SINGLE_EPISODE),
    staleTime: Infinity,
    gcTime: 0,
  })
  const m = media.data
  const title = m ? (m.episode_label ? `${m.title}, ${m.episode_label}` : m.title) : ''
  useTitle(title)

  const save = useCallback(
    (position_ms: number, duration_ms: number) => {
      if (!m) return
      api.history
        .save({
          media_id: m.local_id,
          episode_id: SINGLE_EPISODE,
          position_ms,
          duration_ms,
          media_type: 'local',
          source_id: 'local',
          title,
          thumbnail_url: m.poster_url,
          page_url: `local:${m.local_id}`,
        })
        .then(() => client.invalidateQueries({ queryKey: keys.history }))
        .catch(() => {})
    },
    [client, m, title],
  )

  const item = m && localToSavable(m)
  const subtitleFile = m?.subtitle_path?.split(/[\\/]/).at(-1)
  return (
    <div className="watch">
      <header className="watch-top">
        <Button variant="quiet" icon={ArrowLeft} onClick={() => void navigate(-1)}>
          Kembali
        </Button>
        <h1 className="clip grow">{title}</h1>
        {item && (
          <>
            <FavoriteButton item={item} />
            <SaveMenu item={item} />
          </>
        )}
      </header>
      <div className="watch-scroll">
        <div className="screen">
          {failed ? (
            <ErrorState
              error={
                new Error(
                  `File .${m?.extension} ini memakai codec yang tidak didukung pemutar bawaan. Konversi ke MP4 (H.264 dan AAC) agar bisa diputar di sini.`,
                )
              }
            />
          ) : media.isError ? (
            <ErrorState error={media.error} retry={() => void media.refetch()} />
          ) : (
            m &&
            target.isFetched && (
              <VideoPlayer
                key={id}
                src={api.local.streamUrl(id)}
                title={title}
                startAt={(target.data?.resume_position_ms ?? 0) / 1000}
                onProgress={save}
                onError={() => setFailed(true)}
                subtitleNote={
                  subtitleFile &&
                  `Engine menemukan ${subtitleFile} di folder yang sama. Buka file itu untuk menampilkannya.`
                }
              />
            )
          )}
        </div>
        {m?.overview && (
          <div className="manuscript watch-manuscript">
            <section className="ms-section">
              <header className="ms-section-head">
                <h2>Sinopsis</h2>
              </header>
              <p className="ms-prose">{m.overview}</p>
            </section>
          </div>
        )}
      </div>
    </div>
  )
}
