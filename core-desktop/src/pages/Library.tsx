import { useQuery } from '@tanstack/react-query'
import { Play, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { Link, Navigate, useParams, useSearchParams } from 'react-router'
import { GridSkeleton, SavedCard } from '../components/cards'
import { STATUS_LABEL } from '../components/SaveMenu'
import { Art, Button, Chips, Confirm, Empty, ErrorState, IconButton, Progress, Tabs } from '../components/ui'
import { api } from '../lib/api'
import { keys, useAction, useDownloads, useLibrary, useTitle } from '../lib/hooks'
import type { DownloadJob, WatchHistoryItem } from '../lib/types'
import { bytes, clock, dateOf, downloadLabels, labelKey, TYPE_LABEL, watchHref } from '../lib/util'
import { fromSavable, usePlayer } from '../player/PlayerContext'
import { historyHref, historyToSavable } from './Home'

const TABS = [
  { to: '/library', label: 'Favorit dan status', end: true },
  { to: '/library/history', label: 'Riwayat' },
  { to: '/library/downloads', label: 'Unduhan' },
]

const TYPES = [
  { value: 'all', label: 'Semua jenis' },
  { value: 'anime', label: 'Anime' },
  { value: 'movie', label: 'Film' },
  { value: 'series', label: 'Series' },
  { value: 'music', label: 'Musik' },
  { value: 'local', label: 'Lokal' },
] as const
const typeOf = (v: string | null) => TYPES.find((t) => t.value === v)?.value ?? 'all'

function Saved() {
  const [params, setParams] = useSearchParams()
  const type = typeOf(params.get('type'))
  const status = params.get('status') ?? 'favorite'
  const q = useLibrary()
  const set = (next: Record<string, string>) =>
    setParams({ ...Object.fromEntries(params), ...next }, { replace: true })

  if (q.isPending) return <GridSkeleton />
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  const items = q.data.filter(
    (i) => (type === 'all' || i.media_type === type) && (status === 'favorite' ? i.is_favorite : i.status === status),
  )
  return (
    <>
      <div className="stack">
        <Chips
          label="Status"
          value={status}
          options={[
            { value: 'favorite', label: 'Favorit' },
            ...Object.entries(STATUS_LABEL).map(([value, label]) => ({ value, label })),
          ]}
          onChange={(s) => set({ status: s })}
        />
        <Chips label="Jenis" value={type} options={TYPES} onChange={(t) => set({ type: t })} />
      </div>
      {items.length ? (
        <div className="grid">
          {items.map((i) => (
            <SavedCard
              key={i.media_id}
              item={i}
              siblings={items}
              badge={i.user_rating ? `${i.user_rating.toLocaleString('id-ID')}/10` : null}
            />
          ))}
        </div>
      ) : (
        <Empty title="Belum ada isinya">
          <p className="muted">Tekan tombol hati atau pilih status dari menu di setiap judul.</p>
        </Empty>
      )}
    </>
  )
}

function HistoryRow({ h, songs }: { h: WatchHistoryItem; songs: WatchHistoryItem[] }) {
  const { playList } = usePlayer()
  const remove = useAction(() => api.history.remove(h.media_id, h.episode_id), { refresh: [keys.history, keys.home] })
  const s = historyToSavable(h)
  const inner = (
    <>
      <span className="row-art">
        <Art src={h.thumbnail_url} title={s.title} />
      </span>
      <span className="grow">
        <span className="clip block strong">{s.title}</span>
        <span className="small muted">{s.subtitle ?? TYPE_LABEL[h.media_type]}</span>
      </span>
    </>
  )
  return (
    <li className="row">
      {h.media_type === 'music' ? (
        <button
          type="button"
          className="row grow row-link"
          onClick={() => playList(songs.map(historyToSavable).map(fromSavable), songs.indexOf(h))}
        >
          {inner}
        </button>
      ) : (
        <Link to={historyHref(h)} className="row grow row-link">
          {inner}
        </Link>
      )}
      <span className="history-progress small muted nums">
        {h.is_completed || h.media_type === 'music' ? (
          h.media_type === 'music' ? 'Didengar' : 'Selesai'
        ) : h.duration_ms > 0 ? (
          <>
            {clock(h.last_position_ms / 1000)} dari {clock(h.duration_ms / 1000)}
            <Progress value={h.last_position_ms / h.duration_ms} label="Progres" />
          </>
        ) : (
          'Dibuka'
        )}
      </span>
      <span className="small muted history-date">{dateOf(h.updated_at)}</span>
      <IconButton icon={Trash2} size={17} label={`Hapus ${s.title} dari riwayat`} onClick={() => remove.mutate(undefined)} />
    </li>
  )
}

function HistoryList() {
  const [params, setParams] = useSearchParams()
  const type = typeOf(params.get('type'))
  const [asking, setAsking] = useState(false)
  const q = useQuery({
    queryKey: [...keys.history, 'list', type],
    queryFn: () => api.history.list({ media_type: type === 'all' ? undefined : type, limit: 200 }),
  })
  const clear = useAction(() => api.history.clear(type === 'all' ? undefined : type), {
    refresh: [keys.history, keys.home],
    done: 'Riwayat dibersihkan',
  })
  const label = TYPES.find((t) => t.value === type)!.label.toLowerCase()
  return (
    <>
      <div className="row wrap">
        <Chips label="Jenis" value={type} options={TYPES} onChange={(t) => setParams({ type: t }, { replace: true })} />
        <span className="grow" />
        {!!q.data?.length && (
          <Button icon={Trash2} onClick={() => setAsking(true)}>
            Bersihkan
          </Button>
        )}
      </div>
      {q.isError && <ErrorState error={q.error} retry={() => void q.refetch()} />}
      {q.data?.length === 0 && (
        <Empty title="Riwayat kosong">
          <p className="muted">Yang Anda tonton dan dengar akan tercatat di sini, di komputer ini saja.</p>
        </Empty>
      )}
      <ul className="rows">
        {q.data?.map((h) => (
          <HistoryRow
            key={`${h.media_id}|${h.episode_id}`}
            h={h}
            songs={q.data.filter((s) => s.media_type === 'music')}
          />
        ))}
      </ul>
      {asking && (
        <Confirm
          title="Bersihkan riwayat?"
          body={
            type === 'all'
              ? 'Semua riwayat dan posisi terakhir di profil ini akan hilang permanen.'
              : `Riwayat ${label} dan posisi terakhirnya di profil ini akan hilang permanen.`
          }
          action="Bersihkan riwayat"
          onConfirm={() => clear.mutate(undefined)}
          onClose={() => setAsking(false)}
        />
      )}
    </>
  )
}

const JOB: Record<string, string> = {
  queued: 'Menunggu',
  downloading: 'Mengunduh',
  completed: 'Selesai',
  failed: 'Gagal. Buka judulnya lalu unduh lagi.',
}

function Downloads() {
  const q = useDownloads()
  const [asking, setAsking] = useState<DownloadJob | null>(null)
  const remove = useAction(api.downloads.remove, {
    refresh: [keys.downloads, keys.storage, keys.home],
    done: 'Unduhan dihapus',
  })
  const labels = downloadLabels()
  const nameOf = (d: DownloadJob) => {
    const l = labels[labelKey(d.media_id, d.episode_id)]
    return l ? (l.episode ? `${l.title}, ${l.episode}` : l.title) : (d.local_path.split(/[\\/]/).at(-1) ?? d.download_id)
  }
  if (q.isPending) return <p className="muted">Memuat unduhan...</p>
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  if (!q.data.length)
    return (
      <Empty title="Belum ada unduhan">
        <p className="muted">Tombol Unduh ada di halaman tonton. Hasilnya diputar dari disk, tanpa internet.</p>
      </Empty>
    )
  return (
    <>
      <ul className="rows">
        {q.data.map((d) => {
          const l = labels[labelKey(d.media_id, d.episode_id)]
          const running = d.status === 'downloading' || d.status === 'queued'
          return (
            <li key={d.download_id} className="row">
              <span className="row-art">
                <Art src={l?.thumbnail_url} title={nameOf(d)} />
              </span>
              <span className="grow">
                <span className="clip block strong">{nameOf(d)}</span>
                <span className={`small nums ${d.status === 'failed' ? 'error-text' : 'muted'}`}>
                  {JOB[d.status] ?? d.status}
                  {d.status !== 'failed' &&
                    `, ${bytes(d.downloaded_bytes)}${running && d.file_size_bytes ? ` dari ${bytes(d.file_size_bytes)}` : ''}`}
                </span>
                {running && d.file_size_bytes > 0 && (
                  <Progress value={d.downloaded_bytes / d.file_size_bytes} label="Progres unduhan" />
                )}
              </span>
              {l && d.status !== 'queued' && (
                <Link
                  className="btn btn-secondary"
                  to={watchHref({
                    kind: l.media_type,
                    source: l.source_id,
                    url: l.page_url,
                    mediaId: d.media_id,
                    episodeId: d.episode_id,
                  })}
                >
                  <Play size={16} fill="currentColor" />
                  {d.status === 'completed' ? 'Putar' : 'Buka'}
                </Link>
              )}
              <IconButton icon={Trash2} label={`Hapus unduhan ${nameOf(d)}`} onClick={() => setAsking(d)} />
            </li>
          )
        })}
      </ul>
      {asking && (
        <Confirm
          title="Hapus unduhan?"
          body={`File video dan subtitle "${nameOf(asking)}" akan dihapus permanen dari disk.`}
          action="Hapus unduhan"
          onConfirm={() => remove.mutate(asking.download_id)}
          onClose={() => setAsking(null)}
        />
      )}
    </>
  )
}

export function LibraryPage() {
  useTitle('Perpustakaan')
  const { section } = useParams()
  const body = section === undefined ? <Saved /> : section === 'history' ? <HistoryList /> : section === 'downloads' ? <Downloads /> : null
  if (!body) return <Navigate to="/library" replace />
  return (
    <div className="page">
      <h1>Perpustakaan</h1>
      <Tabs items={TABS} label="Bagian perpustakaan" />
      {body}
    </div>
  )
}
