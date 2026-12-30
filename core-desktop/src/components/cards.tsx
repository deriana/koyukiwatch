import { useInfiniteQuery, type QueryKey } from '@tanstack/react-query'
import { ChevronLeft, ChevronRight, Pause, Play } from 'lucide-react'
import { memo, useEffect, useRef, useState, type ReactNode } from 'react'
import { Link } from 'react-router'
import type { HomeCardItem, MediaItem, SavableItem } from '../lib/types'
import { sourceShort } from '../lib/sources'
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
  rank?: number
}

export const Poster = memo(function Poster(p: PosterProps) {
  const body = (
    <>
      <span className="poster-frame">
        <Art src={p.image} title={p.title} className={p.square ? 'square' : 'tall'} />
        {p.badge && <span className="badge">{p.badge}</span>}
        {p.onClick && (
          <span className="poster-play" aria-hidden="true">
            <Play size={18} fill="currentColor" />
          </span>
        )}
        {p.progress !== undefined && <Progress value={p.progress} label="Progres" />}
      </span>
      <span className="poster-title">{p.title}</span>
      {p.meta && <span className="poster-meta">{p.meta}</span>}
    </>
  )
  return (
    <article className={`poster ${p.rank ? 'poster-ranked' : ''}`}>
      {p.rank && (
        <span className="nf-rank nums" aria-hidden="true">
          {p.rank}
        </span>
      )}
      <div className="poster-inner">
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
      </div>
    </article>
  )
})

export const MediaCard = memo(function MediaCard({ card, rank }: { card: MediaItem | HomeCardItem; rank?: number }) {
  const item = cardToSavable(card)
  const origin = sourceShort(card.source_id)
  const rawMeta = 'subtitle_meta' in card ? card.subtitle_meta : null
  const badge = ('badge' in card && card.badge) ? card.badge : origin
  const meta = [origin, rawMeta].filter(Boolean).join(' · ') || null
  return (
    <Poster
      title={card.raw_title}
      image={card.thumbnail_url}
      href={itemHref(item)}
      badge={badge}
      meta={meta}
      item={item}
      rank={rank}
    />
  )
})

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
  const origin = sourceShort(item.source_id)
  const meta = [origin, item.subtitle].filter(Boolean).join(' · ') || null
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
      badge={badge ?? origin}
      meta={meta}
      item={item}
      actions={actions}
    />
  )
}

export function Shelf({
  title,
  more,
  moreLabel = 'Lihat semua',
  ranked,
  children,
}: {
  title: string
  more?: string
  moreLabel?: string
  ranked?: boolean
  children: ReactNode
}) {
  const track = useRef<HTMLDivElement>(null)
  const [page, setPage] = useState(0)
  const [pages, setPages] = useState(1)
  const [canPrev, setCanPrev] = useState(false)
  const [canNext, setCanNext] = useState(false)

  useEffect(() => {
    const el = track.current
    if (!el) return
    const sync = () => {
      const maxScroll = Math.max(0, el.scrollWidth - el.clientWidth)
      if (maxScroll <= 12) {
        setPages(1)
        setPage(0)
        setCanPrev(false)
        setCanNext(false)
        return
      }
      const step = Math.max(1, el.clientWidth * 0.86)
      const total = Math.min(6, Math.max(2, Math.ceil(maxScroll / step) + 1))
      const ratio = el.scrollLeft / maxScroll
      setPages(total)
      setPage(Math.min(total - 1, Math.round(ratio * (total - 1))))
      setCanPrev(el.scrollLeft > 12)
      setCanNext(el.scrollLeft < maxScroll - 12)
    }
    sync()
    el.addEventListener('scroll', sync, { passive: true })
    const ro = new ResizeObserver(sync)
    ro.observe(el)
    return () => {
      el.removeEventListener('scroll', sync)
      ro.disconnect()
    }
  }, [children])

  const move = (dir: number) => {
    const el = track.current
    if (!el) return
    el.scrollBy({ left: dir * el.clientWidth * 0.86, behavior: 'smooth' })
  }

  const jumpTo = (targetPage: number) => {
    const el = track.current
    if (!el || pages <= 1) return
    const maxScroll = Math.max(0, el.scrollWidth - el.clientWidth)
    el.scrollTo({ left: (targetPage / (pages - 1)) * maxScroll, behavior: 'smooth' })
  }

  return (
    <section className={`shelf ${ranked ? 'shelf-ranked' : ''}`}>
      <header className="shelf-head">
        <div className="shelf-head-left">
          <h2>{title}</h2>
          {more && (
            <Link to={more} className="shelf-more-link">
              {moreLabel}
            </Link>
          )}
        </div>
        {pages > 1 && (
          <div className="shelf-dots" aria-label={`Halaman baris ${title}`}>
            {Array.from({ length: pages }, (_, i) => (
              <button
                key={i}
                type="button"
                aria-label={`Halaman ${i + 1}`}
                aria-pressed={i === page}
                className={`shelf-dot ${i === page ? 'is-active' : ''}`}
                onClick={() => jumpTo(i)}
              />
            ))}
          </div>
        )}
      </header>

      <div className="shelf-viewport">
        {canPrev && (
          <button
            type="button"
            className="shelf-arrow is-prev"
            aria-label={`Geser ${title} ke kiri`}
            onClick={() => move(-1)}
          >
            <ChevronLeft size={20} aria-hidden="true" />
          </button>
        )}
        <div className="shelf-track" ref={track}>
          {children}
        </div>
        {canNext && (
          <button
            type="button"
            className="shelf-arrow is-next"
            aria-label={`Geser ${title} ke kanan`}
            onClick={() => move(1)}
          >
            <ChevronRight size={20} aria-hidden="true" />
          </button>
        )}
      </div>
    </section>
  )
}

export function ShelfSkeleton({ square }: { square?: boolean }) {
  return (
    <section className="shelf" aria-hidden="true">
      <div className="shelf-head">
        <span className="skeleton skeleton-title" />
      </div>
      <div className="shelf-track">
        {Array.from({ length: 6 }, (_, i) => (
          <span key={i} className={`poster skeleton ${square ? 'square' : 'tall'}`} />
        ))}
      </div>
    </section>
  )
}

export function GridSkeleton() {
  return (
    <div className="grid" aria-hidden="true">
      {Array.from({ length: 10 }, (_, i) => (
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
  filterText,
  sort = 'default',
}: {
  queryKey: QueryKey
  load: (page: number) => Promise<(HomeCardItem | MediaItem)[]>
  single?: boolean
  filterText?: string
  sort?: 'default' | 'az' | 'za'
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
  let cards = [...new Map(q.data.pages.flat().map((c) => [c.page_url, c])).values()]
  const needle = filterText?.trim().toLowerCase() ?? ''
  if (needle) {
    cards = cards.filter((c) => c.raw_title.toLowerCase().includes(needle))
  }
  if (sort === 'az') {
    cards = cards.toSorted((a, b) => a.raw_title.localeCompare(b.raw_title, 'id'))
  } else if (sort === 'za') {
    cards = cards.toSorted((a, b) => b.raw_title.localeCompare(a.raw_title, 'id'))
  }
  if (!cards.length)
    return (
      <Empty title={needle ? `Tidak ada judul cocok dengan "${filterText}"` : 'Tidak ada judul di sini'}>
        <p className="muted">
          {needle
            ? 'Coba kata kunci lain atau muat lebih banyak halaman katalog.'
            : 'Sumber mengembalikan daftar kosong. Cek kesehatannya di Pengaturan, bagian Sumber.'}
        </p>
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
          <li key={t.id} className={active ? 'is-active' : ''}>
            <button
              type="button"
              className="track-play"
              aria-label={`${playing ? 'Jeda' : 'Putar'} ${t.title}`}
              onClick={() => (active ? toggle() : playList(tracks, i))}
            >
              <Art src={t.cover} title={t.title} className="square" />
              {playing ? <Pause size={18} fill="currentColor" /> : <Play size={18} fill="currentColor" />}
            </button>
            <div className="grow">
              <span className="clip block strong">{t.title}</span>
              <Link to={artistHref(t.artist)} className="small muted link clip block">
                {t.artist}
              </Link>
            </div>
            <span className="small muted track-source">{sourceShort(t.source)}</span>
            {durations?.[i] ? <span className="small muted nums track-time">{clock(durations[i])}</span> : null}
            <SaveMenu item={toSavable(t)} />
          </li>
        )
      })}
    </ol>
  )
}
