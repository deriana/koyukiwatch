import { useQuery, useQueryClient } from '@tanstack/react-query'
import {
  AlertTriangle,
  ArrowDownUp,
  ArrowLeft,
  Check,
  Download,
  ExternalLink,
  Eye,
  EyeOff,
  HardDrive,
  LoaderCircle,
  Play,
  ShieldCheck,
} from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router'
import { FavoriteButton, SaveMenu } from '../components/SaveMenu'
import { useToast } from '../components/Toast'
import { Art, Button, ErrorState, Menu, MenuItem, Switch } from '../components/ui'
import { api } from '../lib/api'
import { ascending, episodeLabel } from '../lib/episodes'
import { keys, useAction, useDownloads, useStored, useTitle } from '../lib/hooks'
import { sourceName } from '../lib/sources'
import type { MirrorStreamOption, StreamSource } from '../lib/types'
import { asMediaType, downloadLabels, labelKey, rememberDownload, SINGLE_EPISODE, titleHref, watchHref } from '../lib/util'
import { VideoPlayer } from '../player/VideoPlayer'
import { detailKey, detailToSavable, LinkGroups } from './Title'

const height = (q: string) => Number(q.match(/\d{3,4}/)?.[0] ?? 0)
const EP_PAGE_SIZE = 20

function isValidHttpUrl(raw: string | null | undefined): raw is string {
  if (!raw) return false
  const trimmed = raw.trim()
  if (!trimmed || trimmed === '#' || trimmed.startsWith('about:') || trimmed.startsWith('javascript:')) return false
  try {
    const parsed = new URL(trimmed)
    return parsed.protocol === 'http:' || parsed.protocol === 'https:'
  } catch {
    return false
  }
}

type Choice =
  | { type: 'direct'; url: string }
  | { type: 'embed'; url: string; label: string; mirrorKey?: string }

export function WatchPage() {
  const { kind = 'movie' } = useParams()
  const [params] = useSearchParams()
  const source = params.get('source') ?? ''
  const url = params.get('url') ?? ''
  const rawEp = params.get('ep')
  const ep = rawEp === SINGLE_EPISODE ? null : rawEp
  const client = useQueryClient()
  const navigate = useNavigate()
  const toast = useToast()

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
    staleTime: 60_000,
    gcTime: 60_000,
  })

  const [quality, setQuality] = useStored('core.quality', 720)
  const [guard, setGuard] = useStored('core.block-popups', true)
  const [hideDead, setHideDead] = useStored('nahiwatch.hide-dead-servers', true)
  const [picked, setPicked] = useState<Choice | null>(null)
  const [brokenDirect, setBrokenDirect] = useState<string[]>([])
  const [deadMirrors, setDeadMirrors] = useState<string[]>([])
  const [deadMainEmbed, setDeadMainEmbed] = useState(false)
  const [resolvedMirrors, setResolvedMirrors] = useState<Record<string, string>>({})
  const [probing, setProbing] = useState(false)
  const [newestEps, setNewestEps] = useState(false)
  const [epPage, setEpPage] = useState(0)

  useEffect(() => {
    setPicked(null)
    setBrokenDirect([])
    setDeadMirrors([])
    setDeadMainEmbed(false)
    setResolvedMirrors({})
    setProbing(false)
  }, [pageUrl])

  const direct = useMemo(
    () =>
      (streams.data?.direct_streams ?? [])
        .filter((s) => isValidHttpUrl(s.stream_url))
        .toSorted((a, b) => height(b.quality) - height(a.quality)),
    [streams.data],
  )
  const usableDirect = direct.filter((s) => !brokenDirect.includes(s.stream_url))
  const preferredDirect = usableDirect.find((s) => height(s.quality) <= quality) ?? usableDirect.at(-1)

  const rawEmbed = streams.data?.default_embed_url
  const validMainEmbed = isValidHttpUrl(rawEmbed) ? rawEmbed : null
  const activeMainEmbed = validMainEmbed && !deadMainEmbed ? validMainEmbed : null

  const cleanMirrors = useMemo(() => {
    const seen = new Set<string>()
    const result: MirrorStreamOption[] = []
    for (const m of streams.data?.mirrors ?? []) {
      if (m.is_default) continue
      const content = m.data_content?.trim()
      const name = m.server_name?.trim()
      if (!content || !name) continue
      if (seen.has(content)) continue
      seen.add(content)
      result.push(m)
    }
    return result
  }, [streams.data])

  const visibleMirrors = hideDead
    ? cleanMirrors.filter((m) => !deadMirrors.includes(m.data_content))
    : cleanMirrors

  const deadServerCount =
    deadMirrors.length + (validMainEmbed && deadMainEmbed ? 1 : 0) + brokenDirect.length

  const choice: Choice | null =
    picked ??
    (preferredDirect
      ? { type: 'direct', url: preferredDirect.stream_url }
      : activeMainEmbed
        ? { type: 'embed', url: activeMainEmbed, label: 'Server utama' }
        : null)
  const stream = choice?.type === 'direct' ? direct.find((s) => s.stream_url === choice.url) : undefined

  const mirror = useAction((m: MirrorStreamOption) => api.title.mirror(kind, source, m.data_content), {
    onSuccess: (r, m) => {
      if (isValidHttpUrl(r.embed_url)) {
        setResolvedMirrors((prev) => ({ ...prev, [m.data_content]: r.embed_url! }))
        setDeadMirrors((prev) => prev.filter((k) => k !== m.data_content))
        setPicked({ type: 'embed', url: r.embed_url, label: m.server_name, mirrorKey: m.data_content })
      } else {
        setDeadMirrors((prev) => (prev.includes(m.data_content) ? prev : [...prev, m.data_content]))
        toast(`Server "${m.server_name}" tidak bisa diakses dan difilter.`, 'error')
      }
    },
  })

  const selectMirror = (m: MirrorStreamOption) => {
    const cached = resolvedMirrors[m.data_content]
    if (cached) {
      setPicked({ type: 'embed', url: cached, label: m.server_name, mirrorKey: m.data_content })
      return
    }
    mirror.mutate(m, {
      onError: () => {
        setDeadMirrors((prev) => (prev.includes(m.data_content) ? prev : [...prev, m.data_content]))
      },
    })
  }

  const probeServers = async () => {
    if (!cleanMirrors.length || probing) return
    setProbing(true)
    const nextDead: string[] = []
    const nextResolved: Record<string, string> = {}

    await Promise.allSettled(
      cleanMirrors.map(async (m) => {
        if (resolvedMirrors[m.data_content]) return
        try {
          const r = await api.title.mirror(kind, source, m.data_content)
          if (isValidHttpUrl(r.embed_url)) {
            nextResolved[m.data_content] = r.embed_url
          } else {
            nextDead.push(m.data_content)
          }
        } catch {
          nextDead.push(m.data_content)
        }
      }),
    )

    if (Object.keys(nextResolved).length) {
      setResolvedMirrors((prev) => ({ ...prev, ...nextResolved }))
    }
    if (nextDead.length) {
      setDeadMirrors((prev) => [...new Set([...prev, ...nextDead])])
      toast(`${nextDead.length} server tidak bisa diakses berhasil difilter.`)
    } else {
      toast('Semua server mirror terverifikasi siap dipakai.')
    }
    setProbing(false)
  }

  const markCurrentEmbedBroken = () => {
    if (!choice || choice.type !== 'embed') return
    if (choice.mirrorKey) {
      setDeadMirrors((prev) => (prev.includes(choice.mirrorKey!) ? prev : [...prev, choice.mirrorKey!]))
      toast(`Server "${choice.label}" ditandai bermasalah dan disembunyikan.`)
    } else {
      setDeadMainEmbed(true)
      toast('Server utama ditandai bermasalah dan disembunyikan.')
    }
    setPicked(null)
  }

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
          page_url: url,
        })
        .then(() => client.invalidateQueries({ queryKey: keys.history }))
        .catch(() => {})
    },
    [client, detail.data, episodeId, fullTitle, kind, mediaId, remembered?.thumbnail_url, source, url],
  )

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
  const savable = usableDirect.filter((s) => !s.is_hls)
  const src = isLocal ? localFile.data : choice?.type === 'direct' ? choice.url : undefined
  const problem =
    (!isLocal && detail.error) || target.error || localFile.error || (!isLocal && !streams.data && streams.error)

  const isIdlixExternalOnly =
    !isLocal && source === 'src_film_01' && streams.isSuccess && !choice && !cleanMirrors.length
  const idlixPlayUrl =
    streams.data?.download_groups[0]?.links[0]?.url ??
    (pageUrl ? (pageUrl.includes('?') ? `${pageUrl}&play=1` : `${pageUrl}?play=1`) : url)
  const cleanSearchTitle = useMemo(
    () =>
      (detail.data?.metadata?.clean_title || title)
        .replace(/\(\d{4}\)|sub indo/gi, '')
        .trim(),
    [detail.data?.metadata?.clean_title, title],
  )
  const altLkSearch = useQuery({
    queryKey: ['watch-alt-lk21', cleanSearchTitle],
    queryFn: () => api.search(cleanSearchTitle, 'movie', 1, 'src_film_02'),
    enabled: isIdlixExternalOnly && cleanSearchTitle.length >= 2,
    staleTime: 5 * 60_000,
  })

  const orderedEps = useMemo(() => (newestEps ? episodes.toReversed() : episodes), [episodes, newestEps])
  const epTotalPages = Math.max(1, Math.ceil(orderedEps.length / EP_PAGE_SIZE))
  const safeEpPage = Math.min(epPage, epTotalPages - 1)
  const visibleEps = orderedEps.slice(safeEpPage * EP_PAGE_SIZE, (safeEpPage + 1) * EP_PAGE_SIZE)
  const thumbArtwork = detail.data?.metadata?.backdrop_url ?? detail.data?.poster_url ?? remembered?.thumbnail_url ?? null

  return (
    <div className="watch">
      {/* Screen 3: KinoPoisk slim cinema header */}
      <header className="watch-top">
        <div className="watch-top-inner">
          <button type="button" className="kp-back-btn" onClick={() => void navigate(-1)}>
            <ArrowLeft size={16} aria-hidden="true" />
            <span>Kembali</span>
          </button>

          <h1 className="clip grow">
            <Link to={titleHref(kind, source, url)} className="link">
              {title || 'Memuat judul...'}
            </Link>
            {label && <span className="watch-ep-pill">{label}</span>}
            {source && <span className="small muted"> · {sourceName(source)}</span>}
          </h1>

          {isLocal && (
            <span className="row small ok-text">
              <HardDrive size={15} aria-hidden="true" /> Offline
            </span>
          )}

          {item && (
            <div className="row">
              <FavoriteButton item={item} />
              <SaveMenu item={item} />
            </div>
          )}
        </div>
      </header>

      <div className="watch-scroll">
        <div className="kp-watch-stage">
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
                  setBrokenDirect((b) => [...b, choice.url])
                  setPicked(null)
                  toast('Stream langsung gagal diputar, mencoba alternatif berikutnya.', 'error')
                }}
                onNext={next ? () => void navigate(hrefOf(next.episode_id), { replace: true }) : undefined}
                nextLabel={next && `Berikutnya: ${episodeLabel(next)}`}
                remoteSubtitles={stream?.subtitles}
                extra={
                  !isLocal &&
                  usableDirect.length > 1 && (
                    <Menu
                      trigger={(p) => (
                        <button type="button" className="btn btn-quiet btn-sm" {...p}>
                          {stream?.quality ?? 'Kualitas'}
                        </button>
                      )}
                    >
                      {(close) =>
                        usableDirect.map((s) => (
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
            ) : isIdlixExternalOnly ? (
              <div className="watch-gate-panel">
                <h2>Player IDLIX Memerlukan Verifikasi Browser</h2>
                <p className="muted measure">
                  IDLIX memakai proteksi Cloudflare Turnstile dan memblokir pemutaran iframe di dalam aplikasi.
                  Anda dapat membuka player resmi IDLIX langsung di browser, atau memutar judul yang sama lewat server
                  alternatif Layarkaca21 di bawah.
                </p>
                <div className="row wrap" style={{ justifyContent: 'center' }}>
                  <a
                    href={idlixPlayUrl}
                    target="_blank"
                    rel="noreferrer noopener"
                    className="btn kp-pill-primary"
                  >
                    <ExternalLink size={16} aria-hidden="true" />
                    Buka Player Resmi di Browser (IDLIX)
                  </a>
                </div>
                {altLkSearch.isPending && (
                  <p className="small muted" role="status">
                    Mencari server alternatif di Layarkaca21...
                  </p>
                )}
                {!!altLkSearch.data?.length && (
                  <div className="watch-alt-list">
                    <p className="small strong">Tersedia di server Layarkaca21 (putar langsung di dalam aplikasi):</p>
                    <div className="row wrap" style={{ justifyContent: 'center' }}>
                      {altLkSearch.data.slice(0, 3).map((alt) => (
                        <Link
                          key={alt.media_id}
                          to={
                            alt.category === 'series'
                              ? titleHref(alt.category, alt.source_id, alt.page_url)
                              : watchHref({
                                  kind: alt.category,
                                  source: alt.source_id,
                                  url: alt.page_url,
                                  mediaId: alt.media_id,
                                })
                          }
                          className="btn btn-secondary"
                        >
                          <Play size={15} fill="currentColor" aria-hidden="true" />
                          {alt.raw_title}
                        </Link>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            ) : streams.isSuccess && !choice ? (
              <ErrorState
                error={
                  new Error(
                    visibleMirrors.length
                      ? 'Pilih salah satu server aktif di bawah.'
                      : 'Semua server yang tersedia tidak bisa diakses saat ini.',
                  )
                }
              />
            ) : detail.isSuccess && ep && !episode && !isLocal ? (
              <ErrorState error={new Error('Episode ini tidak ada lagi di sumbernya.')} />
            ) : (
              <p className="video-wait" role="status">
                <LoaderCircle size={40} className="spin" aria-hidden="true" />
                <span>Menyiapkan video</span>
              </p>
            )}
          </div>
        </div>

        {/* Bagian bawah player dalam kontainer 1200px (persis Screen 3) */}
        <div className="kp-container kp-watch-body">
          {!isLocal && streams.data && (
            <section className="ms-section" aria-labelledby="server-heading">
              <header className="ms-section-head wrap">
                <div className="row wrap">
                  <h2 id="server-heading">Server Pemutaran</h2>
                  {deadServerCount > 0 && (
                    <span className="small muted nums">
                      ({deadServerCount} server tidak bisa diakses{hideDead ? ' disembunyikan' : ''})
                    </span>
                  )}
                </div>
                <div className="row wrap">
                  {cleanMirrors.length > 0 && (
                    <Button
                      variant="secondary"
                      icon={ShieldCheck}
                      busy={probing}
                      onClick={() => void probeServers()}
                    >
                      {probing ? 'Memeriksa server...' : 'Filter server mati'}
                    </Button>
                  )}
                  {deadServerCount > 0 && (
                    <Button
                      variant="quiet"
                      icon={hideDead ? Eye : EyeOff}
                      onClick={() => setHideDead(!hideDead)}
                    >
                      {hideDead ? 'Tampilkan server mati' : 'Sembunyikan server mati'}
                    </Button>
                  )}
                  {job ? (
                    <Link to="/library/downloads" className="btn btn-secondary">
                      {job.status === 'completed' ? 'Sudah diunduh' : 'Sedang diunduh'}
                    </Link>
                  ) : (
                    savable.length > 0 && (
                      <Menu
                        trigger={(p) => (
                          <Button variant="primary" icon={Download} busy={download.isPending} {...p}>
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
              </header>

              <div className="chips" role="group" aria-label="Pilih server video">
                {usableDirect.length > 0 && (
                  <button
                    type="button"
                    className="chip"
                    aria-pressed={choice?.type === 'direct'}
                    onClick={() => setPicked(null)}
                  >
                    Langsung, tanpa iklan
                  </button>
                )}
                {validMainEmbed && (!hideDead || !deadMainEmbed) && (
                  <button
                    type="button"
                    className={`chip ${deadMainEmbed ? 'is-dead' : ''}`}
                    aria-pressed={embedUrl === validMainEmbed}
                    onClick={() => {
                      setDeadMainEmbed(false)
                      setPicked({ type: 'embed', url: validMainEmbed, label: 'Server utama' })
                    }}
                  >
                    Server utama{deadMainEmbed ? ' (Bermasalah)' : ''}
                  </button>
                )}
                {visibleMirrors.map((m) => {
                  const isDead = deadMirrors.includes(m.data_content)
                  const isVerified = !!resolvedMirrors[m.data_content]
                  const isActive = choice?.type === 'embed' && choice.mirrorKey === m.data_content
                  return (
                    <button
                      key={m.data_content}
                      type="button"
                      className={`chip ${isDead ? 'is-dead' : ''}`}
                      disabled={mirror.isPending}
                      aria-pressed={isActive}
                      onClick={() => selectMirror(m)}
                    >
                      {m.server_name} {m.quality}
                      {isVerified && !isDead ? ' ✓' : ''}
                      {isDead ? ' (Tidak dapat diakses)' : ''}
                    </button>
                  )
                })}
              </div>

              {embedUrl && (
                <div className="watch-embed-bar">
                  <div className="row wrap grow">
                    <Switch checked={guard} onChange={setGuard} label="Blokir pop-up iklan" />
                    <span className="small muted">
                      Matikan bila server menolak memutar video. Posisi tontonan tidak tersimpan dari iframe.
                    </span>
                  </div>
                  <Button variant="quiet" icon={AlertTriangle} onClick={markCurrentEmbedBroken}>
                    Server ini error? Sembunyikan
                  </Button>
                </div>
              )}

              {streams.data.download_groups.length > 0 && (
                <details className="ms-details-disclosure">
                  <summary>Tautan unduhan dari sumber</summary>
                  <LinkGroups groups={streams.data.download_groups} />
                </details>
              )}
            </section>
          )}

          {/* Grid Episode Visual 5 Kolom (persis Screen 3 di bawah video player) */}
          {episodes.length > 1 && (
            <section className="ms-section" aria-labelledby="watch-ep-heading">
              <header className="ms-section-head wrap">
                <div className="row wrap">
                  <h2 id="watch-ep-heading">Episode</h2>
                  <span className="small muted nums">{episodes.length} episode</span>
                </div>
                <button type="button" className="kp-sort-ghost" onClick={() => setNewestEps(!newestEps)}>
                  <ArrowDownUp size={14} aria-hidden="true" />
                  <span>{newestEps ? 'Terbaru dulu' : 'Dari episode awal'}</span>
                </button>
              </header>

              {epTotalPages > 1 && (
                <div className="kp-season-nums" role="tablist" aria-label="Halaman daftar episode">
                  {Array.from({ length: epTotalPages }, (_, i) => (
                    <button
                      key={i}
                      type="button"
                      role="tab"
                      aria-selected={i === safeEpPage}
                      className={`kp-season-num nums ${i === safeEpPage ? 'is-active' : ''}`}
                      onClick={() => setEpPage(i)}
                    >
                      {i + 1}
                    </button>
                  ))}
                </div>
              )}

              <ol className="kp-ep-grid">
                {visibleEps.map((e) => {
                  const epNum = episodes.findIndex((x) => x.episode_id === e.episode_id) + 1
                  const isCurrent = e.episode_id === episodeId
                  return (
                    <li key={e.episode_id}>
                      <Link
                        replace
                        className={`kp-ep-card ${isCurrent ? 'is-current' : ''}`}
                        to={hrefOf(e.episode_id)}
                        title={e.title}
                        aria-current={isCurrent ? 'true' : undefined}
                      >
                        <span className="kp-ep-thumb">
                          <Art src={thumbArtwork} title={episodeLabel(e)} />
                          <span className="kp-ep-thumb-scrim" aria-hidden="true" />
                          <span className="kp-ep-center-cue" aria-hidden="true">
                            <span className="kp-ep-play-dot">
                              <Play size={14} fill="currentColor" />
                            </span>
                            {isCurrent && <span className="kp-ep-state-label">Sedang diputar</span>}
                          </span>
                        </span>
                        <span className="kp-ep-card-title clip">{episodeLabel(e)}</span>
                        <span className="kp-ep-card-sub nums">
                          EPISODE {epNum}
                          {e.released_at ? ` · ${e.released_at}` : ''}
                        </span>
                      </Link>
                    </li>
                  )
                })}
              </ol>
            </section>
          )}
        </div>
      </div>
    </div>
  )
}
