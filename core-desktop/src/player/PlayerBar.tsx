import {
  ListMusic,
  LoaderCircle,
  MicVocal,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react'
import { Link } from 'react-router'
import { FavoriteButton, SaveMenu } from '../components/SaveMenu'
import { Art, Button, IconButton } from '../components/ui'
import { artistHref, clock } from '../lib/util'
import { toSavable, useAudioDuration, useAudioTime, usePlayer } from './PlayerContext'

function Timeline() {
  const { seek, status } = usePlayer()
  const time = useAudioTime()
  const duration = useAudioDuration()
  return (
    <div className="pb-timeline nums">
      <span>{clock(time)}</span>
      <input
        type="range"
        className="range"
        aria-label="Posisi lagu"
        aria-valuetext={`${clock(time)} dari ${clock(duration)}`}
        min={0}
        max={duration || 1}
        step={0.1}
        value={Math.min(time, duration || 1)}
        disabled={!duration || status === 'loading'}
        style={{ '--fill': `${duration ? (time / duration) * 100 : 0}%` } as React.CSSProperties}
        onChange={(e) => seek(Number(e.target.value))}
      />
      <span>{clock(duration)}</span>
    </div>
  )
}

export function PlayerBar() {
  const p = usePlayer()
  const { track, status } = p
  if (!track) return null
  const item = toSavable(track)
  const togglePanel = (panel: 'queue' | 'lyrics') => p.setPanel(p.panel === panel ? null : panel)
  const RepeatIcon = p.repeat === 'one' ? Repeat1 : Repeat

  return (
    <section className="player-bar" aria-label="Pemutar musik">
      <div className="pb-track">
        <Art src={track.cover} title={track.title} className="pb-cover" eager />
        <div className="grow">
          <p className="clip strong">{track.title}</p>
          {track.artist && (
            <Link to={artistHref(track.artist)} className="clip small muted link block">
              {track.artist}
            </Link>
          )}
        </div>
        <FavoriteButton item={item} />
        <SaveMenu item={item} />
      </div>

      <div className="pb-center">
        <div className="row pb-buttons">
          <IconButton
            icon={Shuffle}
            label="Acak antrean"
            size={18}
            active={p.shuffle}
            onClick={() => p.setShuffle(!p.shuffle)}
          />
          <IconButton icon={SkipBack} label="Sebelumnya" fill onClick={p.previous} />
          <button
            type="button"
            className="pb-play"
            aria-label={status === 'playing' ? 'Jeda' : 'Putar'}
            disabled={status === 'loading' || !!p.embedUrl}
            onClick={p.toggle}
          >
            {status === 'loading' ? (
              <LoaderCircle size={22} className="spin" />
            ) : status === 'playing' ? (
              <Pause size={22} fill="currentColor" />
            ) : (
              <Play size={22} fill="currentColor" />
            )}
          </button>
          <IconButton icon={SkipForward} label="Berikutnya" fill onClick={p.next} />
          <IconButton
            icon={RepeatIcon}
            label={{ off: 'Ulangi: mati', all: 'Ulangi: semua', one: 'Ulangi: satu lagu' }[p.repeat]}
            size={18}
            active={p.repeat !== 'off'}
            onClick={() => p.setRepeat(p.repeat === 'off' ? 'all' : p.repeat === 'all' ? 'one' : 'off')}
          />
        </div>
        {p.embedUrl ? (
          <p className="small muted">Diputar lewat YouTube. Atur jeda dan posisi di jendela videonya.</p>
        ) : status === 'error' ? (
          <p className="small error-text">Audio gagal dimuat. Tekan putar untuk mencoba lagi.</p>
        ) : (
          <Timeline />
        )}
      </div>

      <div className="pb-right">
        {p.canSwitch && (
          <Button variant="quiet" onClick={p.switchOutput}>
            {p.embedUrl ? 'Pakai audio langsung' : 'Versi YouTube'}
          </Button>
        )}
        <IconButton icon={MicVocal} label="Lirik" active={p.panel === 'lyrics'} onClick={() => togglePanel('lyrics')} />
        <IconButton icon={ListMusic} label="Antrean" active={p.panel === 'queue'} onClick={() => togglePanel('queue')} />
        <IconButton
          icon={p.volume === 0 ? VolumeX : Volume2}
          label={p.volume === 0 ? 'Bunyikan' : 'Bisukan'}
          onClick={() => p.setVolume(p.volume === 0 ? 0.8 : 0)}
        />
        <input
          type="range"
          className="range volume"
          aria-label="Volume"
          min={0}
          max={1}
          step={0.01}
          value={p.volume}
          style={{ '--fill': `${p.volume * 100}%` } as React.CSSProperties}
          onChange={(e) => p.setVolume(Number(e.target.value))}
        />
        <IconButton icon={X} label="Tutup pemutar" size={18} onClick={p.stop} />
      </div>
    </section>
  )
}

/** YouTube mensyaratkan pemutarnya terlihat, jadi iframe ditampilkan di atas bar. */
export function YouTubeDock() {
  const { embedUrl, track } = usePlayer()
  if (!embedUrl) return null
  return (
    <iframe
      className="yt-dock"
      src={embedUrl}
      title={`YouTube: ${track?.title ?? ''}`}
      allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
      referrerPolicy="strict-origin-when-cross-origin"
    />
  )
}
