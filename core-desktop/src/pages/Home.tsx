import { useQuery } from '@tanstack/react-query'
import { Info, Play } from 'lucide-react'
import { useState } from 'react'
import { Link } from 'react-router'
import { MediaCard, Poster, SavedCard, Shelf, ShelfSkeleton } from '../components/cards'
import { Art, Empty, ErrorState, Progress } from '../components/ui'
import { api } from '../lib/api'
import { keys, useDownloads, useTitle } from '../lib/hooks'
import type { SavableItem, WatchHistoryItem } from '../lib/types'
import { asMediaType, clock, downloadLabels, labelKey, titleHref, TYPE_LABEL, watchHref } from '../lib/util'

export const historyHref = (h: WatchHistoryItem) =>
  h.source_id === 'local'
    ? `/local/play/${h.media_id}`
    : watchHref({
        kind: h.media_type,
        source: h.source_id,
        url: h.page_url,
        mediaId: h.media_id,
        episodeId: h.episode_id,
      })

export const historyToSavable = (h: WatchHistoryItem): SavableItem => {
  const [artist, ...rest] = h.title.split(' - ')
  const song = h.media_type === 'music' && rest.length > 0
  return {
    media_id: h.media_id,
    media_type: h.media_type,
    source_id: h.source_id,
    title: song ? rest.join(' - ') : h.title,
    subtitle: song ? artist : null,
    thumbnail_url: h.thumbnail_url,
    page_url: h.page_url,
  }
}

interface StageItem {
  key: string
  title: string
  image: string | null
  kind: string
  play: string
  detail: string | null
  resume?: { at: number; of: number }
  overview?: string | null
}

function Stage({ items }: { items: StageItem[] }) {
  const [key, setKey] = useState<string | null>(null)
  const pick = items.find((i) => i.key === key) ?? items[0]
  if (!pick) return null
  const { resume } = pick
  return (
    <section className="stage" aria-label={resume ? 'Lanjutkan menonton' : 'Pilihan hari ini'}>
      <div className="stage-poster">
        <Art key={pick.key} src={pick.image} title={pick.title} className="tall" eager />
      </div>
      <div className="stage-text">
        <h1>{pick.title}</h1>
        {resume ? (
          <div className="stage-resume">
            <p className="nums">
              Berhenti di {clock(resume.at / 1000)} dari {clock(resume.of / 1000)}
            </p>
            <Progress value={resume.at / resume.of} label="Progres tontonan" />
          </div>
        ) : (
          <p className="muted stage-overview">{pick.overview ?? `${TYPE_LABEL[asMediaType(pick.kind)]} terbaru dari sumber Anda`}</p>
        )}
        <div className="row">
          <Link to={pick.play} className="btn btn-primary btn-lg">
            {resume ? <Play size={20} fill="currentColor" /> : <Info size={20} />}
            {resume ? 'Lanjutkan' : 'Buka judul ini'}
          </Link>
          {resume && pick.detail && (
            <Link to={pick.detail} className="btn btn-secondary btn-lg">
              Semua episode
            </Link>
          )}
        </div>
      </div>
      {items.length > 1 && (
        <ul className="stage-list" aria-label="Pilihan lain">
          {items.map((i) => (
            <li key={i.key}>
              <button type="button" aria-pressed={i.key === pick.key} onClick={() => setKey(i.key)}>
                <Art src={i.image} title={i.title} />
                <span className="grow">
                  <span className="clamp2">{i.title}</span>
                  <span className="small muted">
                    {i.resume ? `Sisa ${clock((i.resume.of - i.resume.at) / 1000)}` : TYPE_LABEL[asMediaType(i.kind)]}
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

const MORE: Record<string, string> = {
  anime_ongoing: '/anime/ongoing',
  anime_complete: '/anime/complete',
  anime_batch_latest: '/anime/batch',
}
export const moreHref = (rowId: string) => MORE[rowId]

export function HomePage() {
  useTitle('Beranda')
  const home = useQuery({ queryKey: keys.home, queryFn: api.home })
  const history = useQuery({ queryKey: [...keys.history, 'home'], queryFn: () => api.history.list({ limit: 60 }) })
  const downloads = useDownloads()

  const songs = history.data?.filter((h) => h.media_type === 'music').map(historyToSavable) ?? []
  const watching = history.data?.filter((h) => h.media_type !== 'music' && !h.is_completed) ?? []
  // Tontonan lewat iframe tidak punya durasi, jadi tidak bisa ditampilkan dengan progres.
  const resumable = watching.filter((h) => h.duration_ms > 0).slice(0, 4)

  const stage: StageItem[] = resumable.length
    ? resumable.map((h) => ({
        key: `${h.media_id}|${h.episode_id}`,
        title: h.title,
        image: h.thumbnail_url,
        kind: h.media_type,
        play: historyHref(h),
        detail: h.source_id === 'local' || h.media_type === 'movie' ? null : titleHref(h.media_type, h.source_id, h.page_url),
        resume: { at: h.last_position_ms, of: h.duration_ms },
      }))
    : (home.data?.hero ?? []).slice(0, 4).map((h) => ({
        key: h.media_id,
        title: h.title,
        image: h.poster_url,
        kind: h.category,
        play: titleHref(h.category, h.source_id, h.page_url),
        detail: null,
        overview: h.overview,
      }))

  const labels = downloadLabels()
  const offline = (downloads.data ?? []).flatMap((d) => {
    const label = labels[labelKey(d.media_id, d.episode_id)]
    return d.status === 'completed' && label ? [{ d, label }] : []
  })
  const remote = home.data?.rows.filter((r) => r.kind === 'remote_carousel') ?? []
  const waiting = home.isPending && !stage.length

  return (
    <div className="page">
      {waiting ? <div className="stage skeleton" aria-hidden="true" /> : <Stage items={stage} />}

      {watching.length > resumable.length && (
        <Shelf title="Lanjutkan menonton" more="/library/history">
          {watching.map((h) => (
            <Poster
              key={`${h.media_id}|${h.episode_id}`}
              title={h.title}
              image={h.thumbnail_url}
              href={historyHref(h)}
              progress={h.duration_ms ? h.last_position_ms / h.duration_ms : undefined}
              meta={TYPE_LABEL[h.media_type]}
            />
          ))}
        </Shelf>
      )}

      {offline.length > 0 && (
        <Shelf title="Tersedia offline" more="/library/downloads">
          {offline.map(({ d, label }) => (
            <Poster
              key={d.download_id}
              title={label.title}
              image={label.thumbnail_url}
              meta={label.episode}
              href={watchHref({
                kind: label.media_type,
                source: label.source_id,
                url: label.page_url,
                mediaId: d.media_id,
                episodeId: d.episode_id,
              })}
            />
          ))}
        </Shelf>
      )}

      {songs.length > 0 && (
        <Shelf title="Terakhir didengar" more="/library/history">
          {songs.map((s) => (
            <SavedCard key={s.media_id} item={s} siblings={songs} />
          ))}
        </Shelf>
      )}

      {home.isPending && (
        <>
          <ShelfSkeleton />
          <ShelfSkeleton />
        </>
      )}
      {home.isError && <ErrorState error={home.error} retry={() => void home.refetch()} />}
      {remote.map((r) => (
        <Shelf key={r.row_id} title={r.title} more={moreHref(r.row_id) ?? '/film'}>
          {r.items.map((c, i) => (
            <MediaCard key={`${c.media_id}-${i}`} card={c} />
          ))}
        </Shelf>
      ))}
      {home.isSuccess && !remote.length && (
        <Empty title="Sumber online tidak menjawab">
          <p className="muted">Domain sumber mungkin berpindah. File lokal dan unduhan tetap bisa diputar.</p>
          <Link to="/settings/sources" className="btn btn-secondary">
            Periksa sumber
          </Link>
        </Empty>
      )}
    </div>
  )
}
