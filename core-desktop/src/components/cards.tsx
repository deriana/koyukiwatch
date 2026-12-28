import { useInfiniteQuery, type QueryKey } from '@tanstack/react-query'
import { ChevronLeft, ChevronRight, Pause, Play } from 'lucide-react'
import { useRef, type ReactNode } from 'react'
import { Link } from 'react-router'
import type { HomeCardItem, MediaItem, SavableItem } from '../lib/types'
import { artistHref, cardToSavable, clock, itemHref } from '../lib/util'
import { fromSavable, toSavable, usePlayer, type Track } from '../player/PlayerContext'
import { SaveMenu } from './SaveMenu'
import { Art, Button, Empty, ErrorState, Progress } from './ui'

interface PosterProps {
  title: string
  image: string | null | undefined
  href?: string | null
  onClick?: () => void
  badge?: string | null
  meta?: ReactNode
  progress?: number
  item?: SavableItem
  square?: boolean
  actions?: ReactNode
}

export function Poster(p: PosterProps) {
  const body = (
    <>
      <span className="poster-frame">
        <Art src={p.image} title={p.title} className={p.square ? 'square' : 'tall'} />
        {p.badge && <span className="badge">{p.badge}</span>}
        {p.onClick && (
          <span className="poster-play">
            <Play size={20} fill="currentColor" />
          </span>
        )}
        {p.progress !== undefined && <Progress value={p.progress} label="Progres" />}
      </span>
      <span className="poster-title">{p.title}</span>
      {p.meta && <span className="poster-meta">{p.meta}</span>}
    </>
  )
  return (
    <article className="poster">
      {p.href ? (
        <Link to={p.href} className="poster-hit" title={p.title}>
          {body}
        </Link>
      ) : (
        <button type="button" className="poster-hit" title={p.title} onClick={p.onClick}>
          {body}
        </button>
      )}
      <span className="poster-actions">{p.actions ?? (p.item && <SaveMenu item={p.item} />)}</span>
    </article>
  )
}

export function MediaCard({ card }: { card: MediaItem | HomeCardItem }) {
  const item = cardToSavable(card)
  return (
    <Poster
      title={card.raw_title}
      image={card.thumbnail_url}
      href={itemHref(item)}
      badge={'badge' in card ? card.badge : null}
      meta={'subtitle_meta' in card ? card.subtitle_meta : null}
      item={item}
    />
  )
}

/** Kartu untuk item tersimpan apa pun: musik langsung diputar, sisanya membuka halamannya. */
export function SavedCard({
  item,
  siblings = [item],
  badge,
  actions,
}: {
  item: SavableItem
  siblings?: SavableItem[]
  badge?: string | null
  actions?: ReactNode
}) {
  const { playList } = usePlayer()
  const songs = siblings.filter((i) => i.media_type === 'music')
  return (
    <Poster
      title={item.title}
      image={item.thumbnail_url}
      square={item.media_type === 'music'}
      href={itemHref(item)}
      onClick={
        item.media_type === 'music'
          ? () => playList(songs.map(fromSavable), songs.findIndex((s) => s.media_id === item.media_id))
          : undefined
      }
      badge={badge}
      meta={item.subtitle}
      item={item}
      actions={actions}
    />
  )
}

export function Shelf({ title, more, children }: { title: string; more?: string; children: ReactNode }) {
  const track = useRef<HTMLDivElement>(null)
  const move = (dir: number) =>
    track.current?.scrollBy({ left: dir * track.current.clientWidth * 0.85, behavior: 'smooth' })
  return (
    <section className="shelf">
      <header className="row">
        <h2 className="grow">{title}</h2>
        {more && (
          <Link to={more} className="link muted">
            Lihat semua
          </Link>
        )}
        <span className="shelf-nav">
          <button type="button" className="icon-btn" aria-label={`Geser ${title} ke kiri`} onClick={() => move(-1)}>
            <ChevronLeft size={20} />
          </button>
          <button type="button" className="icon-btn" aria-label={`Geser ${title} ke kanan`} onClick={() => move(1)}>
            <ChevronRight size={20} />
          </button>
        </span>
      </header>
      <div className="shelf-track" ref={track}>
        {children}
      </div>
    </section>
  )
}

export function ShelfSkeleton({ square }: { square?: boolean }) {
  return (
    <section className="shelf" aria-hidden="true">
      <span className="skeleton skeleton-title" />
      <div className="shelf-track">
        {Array.from({ length: 9 }, (_, i) => (
          <span key={i} className={`poster skeleton ${square ? 'square' : 'tall'}`} />
        ))}
      </div>
    </section>
  )
}

export function GridSkeleton() {
  return (
    <div className="grid" aria-hidden="true">
      {Array.from({ length: 14 }, (_, i) => (
        <span key={i} className="skeleton tall" />
      ))}
    </div>
  )
}

/** Situs sumber tidak memberi jumlah halaman; daftar berakhir saat halaman kosong atau berulang. */
export function PagedGrid({
  queryKey,
  load,
  single,
}: {
  queryKey: QueryKey
  load: (page: number) => Promise<(HomeCardItem | MediaItem)[]>
  single?: boolean
}) {
  const q = useInfiniteQuery({
    queryKey,
    queryFn: ({ pageParam }) => load(pageParam),
    initialPageParam: 1,
    getNextPageParam: (last, pages) => {
      const seen = pages.slice(0, -1).some((p) => p[0]?.page_url === last[0]?.page_url)
      return single || !last.length || seen ? undefined : pages.length + 1
    },
  })
  if (q.isPending) return <GridSkeleton />
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  const cards = [...new Map(q.data.pages.flat().map((c) => [c.page_url, c])).values()]
  if (!cards.length)
    return (
      <Empty title="Tidak ada judul di sini">
        <p className="muted">Sumber mengembalikan daftar kosong. Cek kesehatannya di Pengaturan, bagian Sumber.</p>
      </Empty>
    )
  return (
    <>
      <div className="grid">
        {cards.map((c) => (
          <MediaCard key={c.page_url} card={c} />
        ))}
      </div>
      {q.hasNextPage && (
        <div className="load-more">
          <Button busy={q.isFetchingNextPage} onClick={() => void q.fetchNextPage()}>
            Muat lagi
          </Button>
        </div>
      )}
    </>
  )
}

export function TrackList({ tracks, durations }: { tracks: Track[]; durations?: number[] }) {
  const { playList, track: now, status, toggle } = usePlayer()
  return (
    <ol className="tracks">
      {tracks.map((t, i) => {
        const active = now?.id === t.id
        const playing = active && status === 'playing'
        return (
          <li key={`${t.source}-${t.id}-${i}`} className={active ? 'is-active' : ''}>
            <button
              type="button"
              className="track-play"
              aria-label={playing ? `Jeda ${t.title}` : `Putar ${t.title}`}
              onClick={() => (active ? toggle() : playList(tracks, i))}
            >
              <Art src={t.cover} title={t.title} />
              {playing ? <Pause size={18} fill="currentColor" /> : <Play size={18} fill="currentColor" />}
            </button>
            <span className="grow">
              <span className="clip block strong">{t.title}</span>
              {t.artist && (
                <Link to={artistHref(t.artist)} className="clip small muted link">
                  {t.artist}
                </Link>
              )}
            </span>
            <span className="small muted track-source">
              {{ ytmusic: 'YouTube Music', soundcloud: 'SoundCloud', local: 'File lokal' }[t.source]}
            </span>
            {durations && (
              <span className="small muted nums track-time">{durations[i] ? clock(durations[i] / 1000) : ''}</span>
            )}
            <SaveMenu item={toSavable(t)} />
          </li>
        )
      })}
    </ol>
  )
}
