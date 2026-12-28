import { useQueryClient } from '@tanstack/react-query'
import type Hls from 'hls.js'
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from 'react'
import { useToast } from '../components/Toast'
import { api } from '../lib/api'
import { keys, messageOf, useStored } from '../lib/hooks'
import type { MusicTrack, SavableItem } from '../lib/types'
import { SINGLE_EPISODE } from '../lib/util'

export interface Track {
  id: string
  source: 'ytmusic' | 'soundcloud' | 'local'
  title: string
  artist: string
  cover: string | null
  pageUrl: string
  hint: string | null
}

const SOURCE_ID = { ytmusic: 'src_music_01', soundcloud: 'src_music_02', local: 'local' } as const

export const fromMusic = (t: MusicTrack): Track => ({
  id: t.track_id,
  source: t.source === 'soundcloud' ? 'soundcloud' : 'ytmusic',
  title: t.title,
  artist: t.artist,
  cover: t.thumbnail_url,
  pageUrl: t.page_url,
  hint: t.stream_hint,
})

export const fromSavable = (i: SavableItem): Track => ({
  id: i.media_id,
  source:
    i.source_id === 'local'
      ? 'local'
      : i.source_id === 'src_music_02' || i.source_id === 'soundcloud'
        ? 'soundcloud'
        : 'ytmusic',
  title: i.title,
  artist: i.subtitle ?? '',
  cover: i.thumbnail_url ?? null,
  pageUrl: i.page_url,
  hint: i.stream_hint ?? null,
})

export const toSavable = (t: Track): SavableItem => ({
  media_id: t.id,
  media_type: 'music',
  source_id: SOURCE_ID[t.source],
  title: t.title,
  subtitle: t.artist,
  thumbnail_url: t.cover,
  page_url: t.pageUrl,
  stream_hint: t.hint,
})

type Status = 'idle' | 'loading' | 'playing' | 'paused' | 'error'
export type RepeatMode = 'off' | 'all' | 'one'
export type Panel = 'queue' | 'lyrics' | null

interface PlayerValue {
  track: Track | null
  status: Status
  /** Terisi bila lagu diputar lewat iframe YouTube, bukan elemen audio. */
  embedUrl: string | null
  /** Ada audio langsung dan versi YouTube, sehingga pengguna boleh memilih. */
  canSwitch: boolean
  shuffle: boolean
  repeat: RepeatMode
  volume: number
  panel: Panel
  setPanel: (p: Panel) => void
  setVolume: (v: number) => void
  setShuffle: (v: boolean) => void
  setRepeat: (v: RepeatMode) => void
  playList: (tracks: Track[], index?: number) => void
  playQueued: (queueId: string, track: Track) => void
  enqueue: (item: SavableItem, mode: 'append' | 'play_next') => void
  toggle: () => void
  next: () => void
  previous: () => void
  seek: (seconds: number) => void
  switchOutput: () => void
  stop: () => void
}

const PlayerContext = createContext<PlayerValue | null>(null)
export function usePlayer() {
  const value = useContext(PlayerContext)
  if (!value) throw new Error('usePlayer dipakai di luar PlayerProvider')
  return value
}

const audio = new Audio()
audio.preload = 'auto'
export const audioElement = audio

const subscribeTime = (cb: () => void) => {
  const events = ['timeupdate', 'durationchange', 'seeking', 'emptied'] as const
  events.forEach((e) => audio.addEventListener(e, cb))
  return () => events.forEach((e) => audio.removeEventListener(e, cb))
}
export const useAudioTime = () => useSyncExternalStore(subscribeTime, () => audio.currentTime)
export const useAudioDuration = () =>
  useSyncExternalStore(subscribeTime, () => (Number.isFinite(audio.duration) ? audio.duration : 0))

async function resolveStream(track: Track) {
  const ask = (hint: string | null) =>
    api.music.stream({
      source: track.source,
      id: track.id,
      hint,
      title: track.title,
      artist: track.artist,
    })
  if (track.source !== 'soundcloud') return ask(track.hint)
  // Daftar favorit dan riwayat tidak menyimpan stream_hint, dan hint lama bisa kedaluwarsa.
  if (track.hint) {
    try {
      return await ask(track.hint)
    } catch {
      /* cari hint baru di bawah */
    }
  }
  const found = await api.music.search(`${track.artist} ${track.title}`.trim(), 'soundcloud', 10)
  const match = found.find((t) => t.track_id === track.id)
  if (!match?.stream_hint) throw new Error('Lagu ini tidak lagi tersedia di SoundCloud.')
  return ask(match.stream_hint)
}

export function PlayerProvider({ children }: { children: ReactNode }) {
  const client = useQueryClient()
  const toast = useToast()
  const [track, setTrack] = useState<Track | null>(null)
  const [status, setStatus] = useState<Status>('idle')
  const [embedUrl, setEmbedUrl] = useState<string | null>(null)
  const [options, setOptions] = useState<{ direct: string | null; hls: boolean; embed: string | null }>({
    direct: null,
    hls: false,
    embed: null,
  })
  const [panel, setPanel] = useState<Panel>(null)
  const [shuffle, setShuffle] = useStored('core.shuffle', false)
  const [repeat, setRepeat] = useStored<RepeatMode>('core.repeat', 'off')
  const [volume, setVolume] = useStored('core.volume', 0.8)

  const hls = useRef<Hls | null>(null)
  const run = useRef(0)
  const back = useRef<Track[]>([])
  const current = useRef<Track | null>(null)
  const logged = useRef(false)

  useEffect(() => {
    audio.volume = volume
  }, [volume])

  /** Engine menaikkan play_count pada setiap simpan, jadi satu kali dengar hanya dicatat sekali. */
  const log = useCallback(
    (positionMs: number, durationMs: number) => {
      const t = current.current
      if (!t || logged.current) return
      logged.current = true
      const item = toSavable(t)
      api.history
        .save({
          media_id: item.media_id,
          episode_id: SINGLE_EPISODE,
          position_ms: Math.round(positionMs),
          duration_ms: Math.round(durationMs),
          media_type: 'music',
          source_id: item.source_id,
          // Riwayat tidak punya kolom artis.
          title: t.artist ? `${t.artist} - ${t.title}` : t.title,
          thumbnail_url: t.cover,
          page_url: t.pageUrl,
        })
        .then(() => client.invalidateQueries({ queryKey: keys.history }))
        .catch(() => {})
    },
    [client],
  )

  const reset = useCallback(() => {
    hls.current?.destroy()
    hls.current = null
    audio.pause()
    audio.removeAttribute('src')
    audio.load()
    setEmbedUrl(null)
  }, [])

  const openEmbed = useCallback(
    (url: string) => {
      reset()
      setEmbedUrl(url)
      setStatus('playing')
      log(0, 0)
    },
    [log, reset],
  )

  const attach = useCallback(
    async (url: string, isHls: boolean, embed: string | null, token: number) => {
      const fail = () => {
        if (token !== run.current) return
        if (embed) openEmbed(embed)
        else setStatus('error')
      }
      audio.onerror = () => audio.getAttribute('src') && fail()
      if (isHls && !audio.canPlayType('application/vnd.apple.mpegurl')) {
        const { default: HlsLib } = await import('hls.js')
        if (token !== run.current) return
        const h = new HlsLib()
        hls.current = h
        h.on(HlsLib.Events.ERROR, (_, data) => data.fatal && fail())
        h.loadSource(url)
        h.attachMedia(audio)
      } else {
        audio.src = url
      }
      await audio.play().catch((e: DOMException) => {
        if (e.name === 'NotAllowedError') setStatus('paused')
      })
    },
    [openEmbed],
  )

  const start = useCallback(
    async (t: Track) => {
      const token = ++run.current
      reset()
      current.current = t
      logged.current = false
      setTrack(t)
      setStatus('loading')
      setOptions({ direct: null, hls: false, embed: null })
      try {
        if (t.source === 'local') {
          await attach(api.local.streamUrl(t.id), false, null, token)
          return
        }
        const s = await resolveStream(t)
        if (token !== run.current) return
        setOptions({ direct: s.stream_url, hls: s.is_hls, embed: s.embed_url })
        if (s.stream_url) await attach(s.stream_url, s.is_hls, s.embed_url, token)
        else if (s.embed_url) openEmbed(s.embed_url)
        else throw new Error('Sumber tidak memberikan audio untuk lagu ini.')
      } catch (e) {
        if (token !== run.current) return
        setStatus('error')
        toast(messageOf(e), 'error')
      }
    },
    [attach, openEmbed, reset, toast],
  )

  const refreshQueue = useCallback(
    () => client.invalidateQueries({ queryKey: keys.queue }),
    [client],
  )

  const playList = useCallback(
    (tracks: Track[], index = 0) => {
      const first = tracks[index]
      if (!first) return
      if (current.current) back.current.push(current.current)
      void start(first)
      api.queue
        .add(tracks.slice(index + 1, index + 51).map(toSavable), 'replace')
        .then(refreshQueue)
        .catch((e) => toast(messageOf(e), 'error'))
    },
    [refreshQueue, start, toast],
  )

  const playQueued = useCallback(
    (queueId: string, t: Track) => {
      if (current.current) back.current.push(current.current)
      void start(t)
      void api.queue.remove(queueId).catch(() => {}).then(refreshQueue)
    },
    [refreshQueue, start],
  )

  const next = useCallback(async () => {
    try {
      const all = await client.fetchQuery({ queryKey: keys.queue, queryFn: api.queue.list, staleTime: 0 })
      const songs = all.filter((i) => i.media_type === 'music')
      const pick = songs[shuffle ? Math.floor(Math.random() * songs.length) : 0]
      const finished = current.current
      if (repeat === 'all' && finished) await api.queue.add([toSavable(finished)], 'append')
      if (pick) playQueued(pick.queue_id, fromSavable(pick))
      else if (repeat === 'all' && finished) {
        const only = (await api.queue.list()).find((i) => i.media_id === finished.id)
        if (only) playQueued(only.queue_id, finished)
      } else {
        audio.pause()
        setStatus('paused')
      }
    } catch (e) {
      toast(messageOf(e), 'error')
    }
  }, [client, playQueued, repeat, shuffle, toast])

  const previous = useCallback(() => {
    const last = back.current.at(-1)
    if (audio.currentTime > 3 || !last) {
      audio.currentTime = 0
      return
    }
    back.current.pop()
    const now = current.current
    void start(last)
    if (now) void api.queue.add([toSavable(now)], 'play_next').then(refreshQueue).catch(() => {})
  }, [refreshQueue, start])

  const enqueue = useCallback(
    (item: SavableItem, mode: 'append' | 'play_next') => {
      api.queue
        .add([item], mode)
        .then(() => {
          void refreshQueue()
          toast(mode === 'append' ? 'Ditambahkan ke antrean' : 'Diputar setelah ini')
        })
        .catch((e) => toast(messageOf(e), 'error'))
    },
    [refreshQueue, toast],
  )

  const toggle = useCallback(() => {
    if (!current.current) return
    if (status === 'error') void start(current.current)
    else if (audio.paused) void audio.play().catch(() => {})
    else audio.pause()
  }, [start, status])

  const seek = useCallback((s: number) => {
    audio.currentTime = s
  }, [])

  const stop = useCallback(() => {
    run.current++
    reset()
    current.current = null
    setTrack(null)
    setStatus('idle')
  }, [reset])

  const switchOutput = useCallback(() => {
    if (!options.direct || !options.embed) return
    if (embedUrl) {
      const token = ++run.current
      reset()
      setStatus('loading')
      void attach(options.direct, options.hls, options.embed, token)
    } else openEmbed(options.embed)
  }, [attach, embedUrl, openEmbed, options, reset])

  useEffect(() => {
    const onPlaying = () => setStatus('playing')
    const onPause = () => audio.getAttribute('src') && !audio.ended && setStatus('paused')
    const onTime = () => {
      const enough = Math.min(30, (audio.duration || 60) / 2)
      if (audio.currentTime >= enough) log(audio.currentTime * 1000, (audio.duration || 0) * 1000)
    }
    const onEnded = () => {
      if (repeat === 'one') {
        logged.current = false
        audio.currentTime = 0
        void audio.play()
      } else void next()
    }
    audio.addEventListener('playing', onPlaying)
    audio.addEventListener('pause', onPause)
    audio.addEventListener('timeupdate', onTime)
    audio.addEventListener('ended', onEnded)
    return () => {
      audio.removeEventListener('playing', onPlaying)
      audio.removeEventListener('pause', onPause)
      audio.removeEventListener('timeupdate', onTime)
      audio.removeEventListener('ended', onEnded)
    }
  }, [log, next, repeat])

  // Tombol media di keyboard dan kontrol media Windows.
  useEffect(() => {
    const ms = navigator.mediaSession
    if (!ms) return
    ms.metadata = track
      ? new MediaMetadata({
          title: track.title,
          artist: track.artist,
          artwork: track.cover ? [{ src: track.cover }] : [],
        })
      : null
    ms.setActionHandler('play', track ? toggle : null)
    ms.setActionHandler('pause', track ? toggle : null)
    ms.setActionHandler('nexttrack', track ? () => void next() : null)
    ms.setActionHandler('previoustrack', track ? previous : null)
  }, [next, previous, toggle, track])

  const value = useMemo<PlayerValue>(
    () => ({
      track,
      status,
      embedUrl,
      canSwitch: !!options.direct && !!options.embed,
      shuffle,
      repeat,
      volume,
      panel,
      setPanel,
      setVolume,
      setShuffle,
      setRepeat,
      playList,
      playQueued,
      enqueue,
      toggle,
      next: () => void next(),
      previous,
      seek,
      switchOutput,
      stop,
    }),
    [
      track, status, embedUrl, options, shuffle, repeat, volume, panel, setVolume, setShuffle,
      setRepeat, playList, playQueued, enqueue, toggle, next, previous, seek, switchOutput, stop,
    ],
  )

  return <PlayerContext value={value}>{children}</PlayerContext>
}
