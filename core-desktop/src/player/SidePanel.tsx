import { useQuery } from '@tanstack/react-query'
import { Maximize2, Minimize2, Play, X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { useNavigate } from 'react-router'
import { Art, Button, Empty, IconButton } from '../components/ui'
import { api } from '../lib/api'
import { keys, useAction } from '../lib/hooks'
import type { LyricLine, QueueItem } from '../lib/types'
import { itemHref, TYPE_LABEL } from '../lib/util'
import { audioElement, fromSavable, useAudioDuration, usePlayer, type Track } from './PlayerContext'

/** Baris aktif dihitung per frame; React hanya merender saat barisnya berganti. */
function useActiveLine(lines: LyricLine[]) {
  const [active, setActive] = useState(-1)
  useEffect(() => {
    let frame = 0
    const tick = () => {
      const now = audioElement.currentTime * 1000 + 120
      setActive(lines.findLastIndex((l) => l.time_ms <= now))
      frame = requestAnimationFrame(tick)
    }
    tick()
    return () => cancelAnimationFrame(frame)
  }, [lines])
  return active
}

function SyncedLyrics({ lines }: { lines: LyricLine[] }) {
  const { seek } = usePlayer()
  const active = useActiveLine(lines)
  const list = useRef<HTMLOListElement>(null)
  useEffect(() => {
    const calm = matchMedia('(prefers-reduced-motion: reduce)').matches
    list.current?.children[active]?.scrollIntoView({
      block: 'center',
      behavior: calm ? 'auto' : 'smooth',
    })
  }, [active])
  return (
    <ol className="lyrics" ref={list}>
      {lines.map((l, i) => (
        <li key={`${l.time_ms}-${i}`} className={i === active ? 'now' : i < active ? 'past' : ''}>
          <button type="button" onClick={() => seek(l.time_ms / 1000)} aria-current={i === active}>
            {l.text || '♪'}
          </button>
        </li>
      ))}
    </ol>
  )
}

function Lyrics({ track }: { track: Track }) {
  const { embedUrl } = usePlayer()
  const duration = Math.round(useAudioDuration())
  const ready = duration > 0 || !!embedUrl
  const q = useQuery({
    queryKey: ['lyrics', track.source, track.id],
    queryFn: () => api.music.lyrics(track.title, track.artist, duration || undefined),
    enabled: ready,
    staleTime: Infinity,
    retry: false,
  })
  if (q.isPending) return <p className="panel-note muted">Mencari lirik...</p>
  if (q.isError)
    return (
      <Empty title="Lirik tidak ditemukan">
        <p className="muted">LRCLIB belum punya lirik untuk lagu ini.</p>
      </Empty>
    )
  if (q.data.instrumental) return <Empty title="Lagu instrumental" />
  if (q.data.synced_lines.length && !embedUrl) return <SyncedLyrics lines={q.data.synced_lines} />
  const text = q.data.plain_lyrics ?? q.data.synced_lines.map((l) => l.text).join('\n')
  return text ? <p className="lyrics-plain">{text}</p> : <Empty title="Lirik tidak ditemukan" />
}

function Queue() {
  const { playQueued, setPanel } = usePlayer()
  const navigate = useNavigate()
  const q = useQuery({ queryKey: keys.queue, queryFn: api.queue.list })
  const remove = useAction(api.queue.remove, { refresh: [keys.queue] })
  const clear = useAction(() => api.queue.clear(), { refresh: [keys.queue] })

  const open = (i: QueueItem) => {
    if (i.media_type === 'music') return playQueued(i.queue_id, fromSavable(i))
    const href = itemHref(i)
    if (!href) return
    remove.mutate(i.queue_id)
    setPanel(null)
    void navigate(href)
  }

  if (!q.data?.length)
    return (
      <Empty title="Antrean kosong">
        <p className="muted">Pilih "Tambah ke antrean" dari menu lagu, film, atau anime.</p>
      </Empty>
    )
  return (
    <>
      <div className="row panel-note">
        <span className="grow muted small">{q.data.length} berikutnya</span>
        <Button variant="quiet" onClick={() => clear.mutate(undefined)}>
          Kosongkan
        </Button>
      </div>
      <ul className="queue">
        {q.data.map((i) => (
          <li key={i.queue_id} className="queue-item">
            <button type="button" className="row grow" onClick={() => open(i)}>
              <span className="queue-art">
                <Art src={i.thumbnail_url} title={i.title} />
                <Play size={16} fill="currentColor" />
              </span>
              <span className="grow">
                <span className="clip block">{i.title}</span>
                <span className="clip block small muted">
                  {i.media_type === 'music' ? i.subtitle : TYPE_LABEL[i.media_type]}
                </span>
              </span>
            </button>
            <IconButton
              icon={X}
              size={16}
              label={`Hapus ${i.title} dari antrean`}
              onClick={() => remove.mutate(i.queue_id)}
            />
          </li>
        ))}
      </ul>
    </>
  )
}

export function SidePanel() {
  const { panel, setPanel, track } = usePlayer()
  const [wide, setWide] = useState(false)
  const full = wide && panel === 'lyrics'

  useEffect(() => {
    if (!full) return
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && setWide(false)
    addEventListener('keydown', onKey)
    return () => removeEventListener('keydown', onKey)
  }, [full])

  if (!panel) return null
  return (
    <aside className={`side-panel ${full ? 'is-full' : ''}`} aria-label={panel === 'lyrics' ? 'Lirik' : 'Antrean'}>
      <header className="row">
        <div className="grow">
          <h2>{panel === 'lyrics' ? (full && track ? track.title : 'Lirik') : 'Antrean'}</h2>
          {full && track && <p className="muted">{track.artist}</p>}
        </div>
        {panel === 'lyrics' && (
          <IconButton
            icon={full ? Minimize2 : Maximize2}
            size={18}
            label={full ? 'Kecilkan lirik' : 'Lirik layar penuh'}
            onClick={() => setWide(!wide)}
          />
        )}
        <IconButton icon={X} label="Tutup panel" onClick={() => setPanel(null)} />
      </header>
      <div className="side-scroll">
        {panel === 'queue' ? (
          <Queue />
        ) : track ? (
          <Lyrics key={track.id} track={track} />
        ) : (
          <Empty title="Belum ada lagu">
            <p className="muted">Putar lagu untuk melihat liriknya di sini.</p>
          </Empty>
        )}
      </div>
    </aside>
  )
}
