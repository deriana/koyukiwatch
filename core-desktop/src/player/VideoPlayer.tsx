import type Hls from 'hls.js'
import {
  Captions,
  Check,
  Gauge,
  LoaderCircle,
  Maximize,
  Minimize,
  Pause,
  Play,
  RotateCcw,
  RotateCw,
  SkipForward,
  Volume2,
  VolumeX,
} from 'lucide-react'
import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { useToast } from '../components/Toast'
import { IconButton, Menu, MenuItem } from '../components/ui'
import { useStored } from '../lib/hooks'
import { clock, toVtt } from '../lib/util'
import { usePlayer } from './PlayerContext'

interface Props {
  src: string
  isHls?: boolean
  title: string
  startAt?: number
  /** Dipanggil saat jeda, selesai, tiap menit, dan saat meninggalkan halaman. */
  onProgress: (positionMs: number, durationMs: number) => void
  onError: () => void
  onNext?: () => void
  nextLabel?: string
  remoteSubtitles?: { url: string; language: string }[]
  subtitleNote?: string
  /** Kontrol tambahan di bar, misalnya pilihan kualitas. */
  extra?: ReactNode
}

const SPEEDS = [0.75, 1, 1.25, 1.5, 2]

export function VideoPlayer(props: Props) {
  const { src, isHls, title, startAt = 0, onNext, nextLabel, remoteSubtitles = [], subtitleNote, extra } = props
  const box = useRef<HTMLDivElement>(null)
  const video = useRef<HTMLVideoElement>(null)
  const file = useRef<HTMLInputElement>(null)
  const toast = useToast()
  const { status, stop } = usePlayer()
  const [state, setState] = useState({ time: 0, duration: 0, buffered: 0, playing: false, waiting: true })
  const [volume, setVolume] = useStored('core.video-volume', 1)
  const [speed, setSpeed] = useState(1)
  const [full, setFull] = useState(false)
  const [idle, setIdle] = useState(false)
  const [sub, setSub] = useState<{ url: string; label: string } | null>(null)
  const position = useRef(startAt)
  const idleTimer = useRef(0)
  const live = useRef(props)
  live.current = props

  // Musik berhenti saat video dibuka agar suaranya tidak bertumpuk.
  const musicOn = useRef(status !== 'idle')
  useEffect(() => {
    if (musicOn.current) stop()
  }, [stop])

  const report = useCallback(() => {
    const v = video.current
    if (v && v.currentTime > 5 && Number.isFinite(v.duration))
      live.current.onProgress(Math.round(v.currentTime * 1000), Math.round(v.duration * 1000))
  }, [])

  useEffect(() => {
    const v = video.current
    if (!v) return
    let hls: Hls | null = null
    let gone = false
    setState((s) => ({ ...s, waiting: true }))
    if (isHls && !v.canPlayType('application/vnd.apple.mpegurl')) {
      void import('hls.js').then(({ default: HlsLib }) => {
        if (gone) return
        hls = new HlsLib()
        hls.on(HlsLib.Events.ERROR, (_, d) => d.fatal && live.current.onError())
        hls.loadSource(src)
        hls.attachMedia(v)
      })
    } else v.src = src
    const minute = setInterval(() => !v.paused && report(), 60_000)
    return () => {
      gone = true
      clearInterval(minute)
      report()
      if (v.currentTime > 0) position.current = v.currentTime
      hls?.destroy()
      v.removeAttribute('src')
      v.load()
    }
  }, [src, isHls, report])

  useEffect(() => {
    if (video.current) video.current.volume = volume
  }, [volume])

  useEffect(() => () => void (sub && URL.revokeObjectURL(sub.url)), [sub])

  useEffect(() => {
    const onFull = () => setFull(!!document.fullscreenElement)
    document.addEventListener('fullscreenchange', onFull)
    return () => document.removeEventListener('fullscreenchange', onFull)
  }, [])

  const toggle = () => {
    const v = video.current
    if (!v) return
    if (v.paused) void v.play().catch(() => {})
    else v.pause()
  }
  const jump = (d: number) => {
    const v = video.current
    if (v) v.currentTime = Math.max(0, Math.min(v.duration || 0, v.currentTime + d))
  }
  const toggleFull = () =>
    void (document.fullscreenElement ? document.exitFullscreen() : box.current?.requestFullscreen())
  const wake = () => {
    setIdle(false)
    clearTimeout(idleTimer.current)
    idleTimer.current = window.setTimeout(() => setIdle(true), 2800)
  }

  const act = useRef({ toggle, jump, toggleFull, wake, setVolume })
  act.current = { toggle, jump, toggleFull, wake, setVolume }
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement
      if (e.ctrlKey || e.metaKey || e.altKey || el.closest('input, textarea, select, dialog, [popover]')) return
      const a = act.current
      const k = e.key.toLowerCase()
      if (k === ' ' && el.closest('button, a')) return
      const run: Record<string, () => void> = {
        ' ': a.toggle,
        k: a.toggle,
        arrowleft: () => a.jump(-10),
        arrowright: () => a.jump(10),
        arrowup: () => a.setVolume((v) => Math.min(1, v + 0.1)),
        arrowdown: () => a.setVolume((v) => Math.max(0, v - 0.1)),
        m: () => a.setVolume((v) => (v ? 0 : 1)),
        f: a.toggleFull,
      }
      if (!run[k]) return
      e.preventDefault()
      run[k]()
      a.wake()
    }
    addEventListener('keydown', onKey)
    return () => {
      removeEventListener('keydown', onKey)
      clearTimeout(idleTimer.current)
    }
  }, [])

  const loadSubtitle = (text: string, label: string) =>
    setSub({ url: URL.createObjectURL(new Blob([toVtt(text)], { type: 'text/vtt' })), label })

  const hide = idle && state.playing
  return (
    <div ref={box} className={`video ${hide ? 'is-idle' : ''}`} onPointerMove={wake} onFocus={wake}>
      <video
        ref={video}
        aria-label={title}
        autoPlay
        playsInline
        onClick={toggle}
        onDoubleClick={toggleFull}
        onLoadedMetadata={(e) => {
          const v = e.currentTarget
          // Yang sudah hampir selesai diputar dari awal lagi.
          if (position.current > 5 && position.current < v.duration * 0.95) v.currentTime = position.current
          v.playbackRate = speed
          v.volume = volume
          setState((s) => ({ ...s, duration: v.duration }))
        }}
        onTimeUpdate={(e) => {
          const v = e.currentTarget
          const buffered = v.buffered.length ? v.buffered.end(v.buffered.length - 1) : 0
          setState((s) => ({ ...s, time: v.currentTime, buffered }))
        }}
        onPlaying={() => setState((s) => ({ ...s, playing: true, waiting: false }))}
        onCanPlay={() => setState((s) => ({ ...s, waiting: false }))}
        onWaiting={() => setState((s) => ({ ...s, waiting: true }))}
        onPause={() => {
          setState((s) => ({ ...s, playing: false }))
          report()
        }}
        onEnded={() => onNext?.()}
        onError={(e) => e.currentTarget.getAttribute('src') && props.onError()}
      >
        {sub && <track key={sub.url} kind="subtitles" src={sub.url} label={sub.label} default />}
      </video>

      {state.waiting && (
        <span className="video-wait" role="status">
          <LoaderCircle size={44} className="spin" />
          <span className="sr-only">Memuat video</span>
        </span>
      )}

      <div className="video-controls">
        <input
          type="range"
          className="range"
          aria-label="Posisi video"
          aria-valuetext={`${clock(state.time)} dari ${clock(state.duration)}`}
          min={0}
          max={state.duration || 1}
          step={0.1}
          value={Math.min(state.time, state.duration || 1)}
          style={
            {
              '--fill': `${state.duration ? (state.time / state.duration) * 100 : 0}%`,
              '--buffer': `${state.duration ? (state.buffered / state.duration) * 100 : 0}%`,
            } as React.CSSProperties
          }
          onChange={(e) => {
            if (video.current) video.current.currentTime = Number(e.target.value)
          }}
        />
        <div className="row">
          <IconButton icon={state.playing ? Pause : Play} label={state.playing ? 'Jeda' : 'Putar'} fill size={24} onClick={toggle} />
          <IconButton icon={RotateCcw} label="Mundur 10 detik" onClick={() => jump(-10)} />
          <IconButton icon={RotateCw} label="Maju 10 detik" onClick={() => jump(10)} />
          {onNext && <IconButton icon={SkipForward} label={nextLabel ?? 'Episode berikutnya'} fill onClick={onNext} />}
          <IconButton
            icon={volume ? Volume2 : VolumeX}
            label={volume ? 'Bisukan' : 'Bunyikan'}
            onClick={() => setVolume(volume ? 0 : 1)}
          />
          <input
            type="range"
            className="range volume"
            aria-label="Volume video"
            min={0}
            max={1}
            step={0.01}
            value={volume}
            style={{ '--fill': `${volume * 100}%` } as React.CSSProperties}
            onChange={(e) => setVolume(Number(e.target.value))}
          />
          <span className="nums small grow">
            {clock(state.time)} / {clock(state.duration)}
          </span>
          {extra}
          <Menu trigger={(p) => <IconButton icon={Captions} label="Subtitle" active={!!sub} {...p} />}>
            {(close) => (
              <>
                {subtitleNote && <p className="menu-note small">{subtitleNote}</p>}
                <MenuItem icon={sub ? undefined : Check} onClick={() => (setSub(null), close())}>
                  Tanpa subtitle
                </MenuItem>
                {sub && <MenuItem icon={Check}>{sub.label}</MenuItem>}
                {remoteSubtitles.map((s) => (
                  <MenuItem
                    key={s.url}
                    onClick={() => {
                      close()
                      fetch(s.url)
                        .then((r) => (r.ok ? r.text() : Promise.reject(new Error())))
                        .then((t) => loadSubtitle(t, s.language))
                        .catch(() => toast('Subtitle itu tidak bisa diambil dari sumbernya.', 'error'))
                    }}
                  >
                    {s.language}
                  </MenuItem>
                ))}
                <MenuItem onClick={() => (close(), file.current?.click())}>Buka file .srt atau .vtt</MenuItem>
              </>
            )}
          </Menu>
          <Menu trigger={(p) => <IconButton icon={Gauge} label={`Kecepatan ${speed}x`} active={speed !== 1} {...p} />}>
            {(close) =>
              SPEEDS.map((s) => (
                <MenuItem
                  key={s}
                  icon={s === speed ? Check : undefined}
                  checked={s === speed}
                  onClick={() => {
                    setSpeed(s)
                    if (video.current) video.current.playbackRate = s
                    close()
                  }}
                >
                  {s.toLocaleString('id-ID')}x
                </MenuItem>
              ))
            }
          </Menu>
          <IconButton icon={full ? Minimize : Maximize} label={full ? 'Keluar layar penuh' : 'Layar penuh'} onClick={toggleFull} />
        </div>
      </div>
      <input
        ref={file}
        type="file"
        accept=".srt,.vtt"
        hidden
        onChange={(e) => {
          const f = e.target.files?.[0]
          if (f) void f.text().then((t) => loadSubtitle(t, f.name))
          e.target.value = ''
        }}
      />
    </div>
  )
}
