import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, Check, Download, HardDrive, LoaderCircle } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router'
import { FavoriteButton, SaveMenu } from '../components/SaveMenu'
import { Button, ErrorState, Menu, MenuItem, Switch } from '../components/ui'
import { api } from '../lib/api'
import { ascending, episodeLabel } from '../lib/episodes'
import { keys, useAction, useDownloads, useStored, useTitle } from '../lib/hooks'
import type { MirrorStreamOption, StreamSource } from '../lib/types'
import { asMediaType, downloadLabels, labelKey, rememberDownload, SINGLE_EPISODE, titleHref, watchHref } from '../lib/util'
import { VideoPlayer } from '../player/VideoPlayer'
import { detailKey, detailToSavable, LinkGroups } from './Title'

const height = (q: string) => Number(q.match(/\d{3,4}/)?.[0] ?? 0)

type Choice = { type: 'direct'; url: string } | { type: 'embed'; url: string; label: string }

export function WatchPage() {
  const { kind = 'movie' } = useParams()
  const [params] = useSearchParams()
  const source = params.get('source') ?? ''
  const url = params.get('url') ?? ''
  const rawEp = params.get('ep')
  // Film tersimpan dengan penanda 'main', bukan ID episode sungguhan.
  const ep = rawEp === SINGLE_EPISODE ? null : rawEp
  const client = useQueryClient()
  const navigate = useNavigate()

  const detail = useQuery({
    queryKey: detailKey(kind, source, url),
    queryFn: () => api.title.detail(kind, source, url),
  })
  const episodes = useMemo(() => ascending(detail.data?.episodes ?? []), [detail.data])
  const index = ep ? episodes.findIndex((e) => e.episode_id === ep) : 0
  const episode = episodes[index]
  const next = index >= 0 ? episodes[index + 1] : undefined

  const mediaId = params.get('id') ?? detail.data?.media_id
  const episodeId = rawEp ?? episode?.episode_id ?? (detail.data ? SINGLE_EPISODE : undefined)
  const remembered = mediaId && episodeId ? downloadLabels()[labelKey(mediaId, episodeId)] : undefined
  const title = detail.data?.raw_title ?? remembered?.title ?? ''
  const label = episode ? episodeLabel(episode) : remembered?.episode
  const fullTitle = label ? `${title}, ${label}` : title
  useTitle(fullTitle)

  // Aturan engine: tanya file lokal dulu sebelum mengambil stream online.
  const target = useQuery({
    queryKey: [...keys.local, 'resolve', mediaId, episodeId],
    queryFn: () => api.playback.resolve(mediaId!, episodeId!),
    enabled: !!mediaId && !!episodeId,
    staleTime: Infinity,
    gcTime: 0,
  })
  const isLocal = target.data?.is_local === true
  const downloads = useDownloads()
  const job = downloads.data?.find(
    (d) => d.media_id === mediaId && d.episode_id === episodeId && d.status !== 'failed',
  )

  /*
   * Engine mengembalikan URI file://, yang tidak boleh dibuka dari halaman http.
   * File unduhan didaftarkan ke media lokal agar bisa diputar lewat endpoint Range.
   */
  const localFile = useQuery({
    queryKey: [...keys.local, 'offline-file', job?.local_path],
    queryFn: async () => {
      const media = await api.local.import({ file_path: job!.local_path, media_type: kind, auto_match: false })
      await api.local.update(media.local_id, {
        title,
        episode_label: label,
        poster_url: detail.data?.poster_url ?? remembered?.thumbnail_url ?? undefined,
      })
      void client.invalidateQueries({ queryKey: keys.media })
      return api.local.streamUrl(media.local_id)
    },
    enabled: isLocal && job?.status === 'completed' && !!title,
    staleTime: Infinity,
  })

  const pageUrl = ep ? episode?.page_url : detail.data ? (episode?.page_url ?? url) : undefined
  const streams = useQuery({
    queryKey: ['streams', kind, source, pageUrl],
    queryFn: () => api.title.streams(kind, source, pageUrl!),
    enabled: !!pageUrl && target.isSuccess && !isLocal,
    // Tautan stream umumnya bertoken dan kedaluwarsa.
    staleTime: 60_000,
    gcTime: 60_000,
  })

  const [quality, setQuality] = useStored('core.quality', 720)
  const [guard, setGuard] = useStored('core.block-popups', true)
  const [picked, setPicked] = useState<Choice | null>(null)
  const [broken, setBroken] = useState<string[]>([])
  useEffect(() => {
    setPicked(null)
    setBroken([])
  }, [pageUrl])

  const direct = useMemo(
    () => (streams.data?.direct_streams ?? []).toSorted((a, b) => height(b.quality) - height(a.quality)),
    [streams.data],
  )
  const usable = direct.filter((s) => !broken.includes(s.stream_url))
  const preferred = usable.find((s) => height(s.quality) <= quality) ?? usable.at(-1)
  const embed = streams.data?.default_embed_url
  const choice: Choice | null =
    picked ??
    (preferred
      ? { type: 'direct', url: preferred.stream_url }
      : embed
        ? { type: 'embed', url: embed, label: 'Server utama' }
        : null)
  const stream = choice?.type === 'direct' ? direct.find((s) => s.stream_url === choice.url) : undefined

  const mirror = useAction((m: MirrorStreamOption) => api.title.mirror(kind, source, m.data_content), {
    onSuccess: (r, m) => {
      if (r.embed_url) setPicked({ type: 'embed', url: r.embed_url, label: m.server_name })
    },
    done: (r) => (r.embed_url ? undefined : 'Server itu tidak memberikan video. Coba server lain.'),
  })

  const save = useCallback(
    (position_ms: number, duration_ms: number) => {
      if (!mediaId || !episodeId) return
      api.history
        .save({
          media_id: mediaId,
          episode_id: episodeId,
          position_ms,
          duration_ms,
          media_type: asMediaType(kind),
          source_id: source,
          title: fullTitle,
          thumbnail_url: detail.data?.poster_url ?? remembered?.thumbnail_url,
          // Selalu halaman judul, supaya daftar episode bisa dimuat lagi saat melanjutkan.
          page_url: url,
        })
        .then(() => client.invalidateQueries({ queryKey: keys.history }))
        .catch(() => {})
    },
    [client, detail.data, episodeId, fullTitle, kind, mediaId, remembered?.thumbnail_url, source, url],
  )

  // Posisi di dalam iframe tidak terbaca, jadi posisi lama dipertahankan alih-alih ditimpa nol.
  const logged = useRef('')
  const embedUrl = choice?.type === 'embed' ? choice.url : null
  useEffect(() => {
    if (!embedUrl || !mediaId || !episodeId || logged.current === episodeId) return
    logged.current = episodeId
    void api.history
      .list({ limit: 200 })
      .then((all) => all.find((h) => h.media_id === mediaId && h.episode_id === episodeId))
      .then((old) => save(old?.last_position_ms ?? 0, old?.duration_ms ?? 0))
      .catch(() => {})
  }, [embedUrl, episodeId, mediaId, save])

  const item = detail.data ? detailToSavable(detail.data) : null
  const download = useAction(
    async (s: StreamSource) => {
      rememberDownload(mediaId!, episodeId!, {
        title,
        episode: label,
        thumbnail_url: detail.data?.poster_url,
        media_type: asMediaType(kind),
        source_id: source,
        page_url: url,
      })
      return api.downloads.start({
        media_id: mediaId!,
        episode_id: episodeId!,
        stream_url: s.stream_url,
        headers: s.headers,
      })
    },
    { refresh: [keys.downloads], done: 'Unduhan dimulai. Pantau di Perpustakaan, bagian Unduhan.' },
  )

  const hrefOf = (id: string) => watchHref({ kind, source, url, mediaId, episodeId: id })
  const savable = direct.filter((s) => !s.is_hls)
  const src = isLocal ? localFile.data : choice?.type === 'direct' ? choice.url : undefined
  const problem =
    (!isLocal && detail.error) || target.error || localFile.error || (!isLocal && !streams.data && streams.error)

  return (
    <div className="watch">
      <header className="watch-top">
        <Button variant="quiet" icon={ArrowLeft} onClick={() => void navigate(-1)}>
          Kembali
        </Button>
        <h1 className="clip grow">
          <Link to={titleHref(kind, source, url)} className="link">
            {title}
          </Link>
          {label && <span className="muted"> {label}</span>}
        </h1>
        {isLocal && (
          <span className="row small ok-text">
            <HardDrive size={16} /> Diputar dari disk
          </span>
        )}
        {item && (
          <>
            <FavoriteButton item={item} />
            <SaveMenu item={item} />
          </>
        )}
      </header>

      <div className={`watch-body ${episodes.length > 1 ? 'has-list' : ''}`}>
        <div className="watch-main">
          <div className="screen">
            {src && target.data ? (
              <VideoPlayer
                key={`${mediaId}-${episodeId}`}
                src={src}
                isHls={stream?.is_hls}
                title={fullTitle}
                startAt={target.data.resume_position_ms / 1000}
                onProgress={save}
                onError={() => {
                  if (isLocal || !choice) return
                  setBroken((b) => [...b, choice.url])
                  setPicked(null)
                }}
                onNext={next ? () => void navigate(hrefOf(next.episode_id), { replace: true }) : undefined}
                nextLabel={next && `Berikutnya: ${episodeLabel(next)}`}
                remoteSubtitles={stream?.subtitles}
                extra={
                  !isLocal &&
                  direct.length > 1 && (
                    <Menu
                      trigger={(p) => (
                        <button type="button" className="btn btn-quiet btn-sm" {...p}>
                          {stream?.quality ?? 'Kualitas'}
                        </button>
                      )}
                    >
                      {(close) =>
                        direct.map((s) => (
                          <MenuItem
                            key={s.stream_url}
                            icon={s.stream_url === src ? Check : undefined}
                            onClick={() => {
                              if (height(s.quality)) setQuality(height(s.quality))
                              setPicked({ type: 'direct', url: s.stream_url })
                              close()
                            }}
                          >
                            {s.quality}
                          </MenuItem>
                        ))
                      }
                    </Menu>
                  )
                }
              />
            ) : embedUrl && !isLocal ? (
              <iframe
                key={`${embedUrl}-${guard}`}
                src={embedUrl}
                title={fullTitle}
                allow="autoplay; encrypted-media; fullscreen; picture-in-picture"
                allowFullScreen
                // Tanpa allow-popups dan allow-top-navigation, iklan tidak bisa membuka tab atau mengganti halaman.
                sandbox={guard ? 'allow-scripts allow-same-origin allow-forms allow-presentation' : undefined}
              />
            ) : problem ? (
              <ErrorState
                error={problem}
                retry={() => {
                  if (detail.isError) void detail.refetch()
                  if (target.isError) void target.refetch()
                  if (localFile.isError) void localFile.refetch()
                  if (streams.isError) void streams.refetch()
                }}
              />
            ) : streams.isSuccess && !choice ? (
              <ErrorState
                error={new Error(streams.data.mirrors.length ? 'Pilih salah satu server di bawah.' : 'Tidak ada stream yang bisa diputar untuk judul ini.')}
              />
            ) : detail.isSuccess && ep && !episode && !isLocal ? (
              <ErrorState error={new Error('Episode ini tidak ada lagi di sumbernya.')} />
            ) : (
              <p className="video-wait" role="status">
                <LoaderCircle size={44} className="spin" />
                <span>Menyiapkan video</span>
              </p>
            )}
          </div>

          {!isLocal && streams.data && (
            <div className="watch-options">
              <div className="row wrap">
                {direct.length > 0 && (
                  <button
                    type="button"
                    className="chip"
                    aria-pressed={choice?.type === 'direct'}
                    onClick={() => {
                      setBroken([])
                      setPicked(null)
                    }}
                  >
                    Langsung, tanpa iklan
                  </button>
                )}
                {embed && (
                  <button
                    type="button"
                    className="chip"
                    aria-pressed={embedUrl === embed}
                    onClick={() => setPicked({ type: 'embed', url: embed, label: 'Server utama' })}
                  >
                    Server utama
                  </button>
                )}
                {streams.data.mirrors
                  .filter((m) => !m.is_default)
                  .map((m) => (
                    <button
                      key={m.data_content}
                      type="button"
                      className="chip"
                      disabled={mirror.isPending}
                      aria-pressed={mirror.variables?.data_content === m.data_content && picked?.type === 'embed' && picked.label === m.server_name}
                      onClick={() => mirror.mutate(m)}
                    >
                      {m.server_name} {m.quality}
                    </button>
                  ))}
                <span className="grow" />
                {job ? (
                  <Link to="/library/downloads" className="btn btn-secondary">
                    {job.status === 'completed' ? 'Sudah diunduh' : 'Sedang diunduh'}
                  </Link>
                ) : (
                  savable.length > 0 && (
                    <Menu
                      trigger={(p) => (
                        <Button icon={Download} busy={download.isPending} {...p}>
                          Unduh
                        </Button>
                      )}
                    >
                      {(close) =>
                        savable.map((s) => (
                          <MenuItem
                            key={s.stream_url}
                            onClick={() => {
                              download.mutate(s)
                              close()
                            }}
                          >
                            {s.quality}
                          </MenuItem>
                        ))
                      }
                    </Menu>
                  )
                )}
              </div>
              {embedUrl && (
                <div className="row wrap embed-note">
                  <Switch checked={guard} onChange={setGuard} label="Blokir pop-up iklan" />
                  <span className="small muted">
                    Matikan bila server menolak memutar video. Posisi tontonan tidak bisa disimpan dari server ini.
                  </span>
                </div>
              )}
              {streams.data.download_groups.length > 0 && (
                <details>
                  <summary>Tautan unduhan dari sumber</summary>
                  <LinkGroups groups={streams.data.download_groups} />
                </details>
              )}
            </div>
          )}
        </div>

        {episodes.length > 1 && (
          <nav className="watch-list" aria-label="Daftar episode">
            <h2>{episodes.length} episode</h2>
            <ol>
              {episodes.map((e) => (
                <li key={e.episode_id}>
                  <Link
                    replace
                    to={hrefOf(e.episode_id)}
                    title={e.title}
                    aria-current={e.episode_id === episodeId ? 'true' : undefined}
                    ref={e.episode_id === episodeId ? (el) => el?.scrollIntoView({ block: 'nearest' }) : undefined}
                  >
                    <span className="clip block">{episodeLabel(e)}</span>
                    {e.released_at && <span className="small muted">{e.released_at}</span>}
                  </Link>
                </li>
              ))}
            </ol>
          </nav>
        )}
      </div>
    </div>
  )
}
