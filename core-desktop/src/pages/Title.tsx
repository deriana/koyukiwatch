import { useQuery } from '@tanstack/react-query'
import { ArrowDownUp, ExternalLink, Play, Star } from 'lucide-react'
import { useState } from 'react'
import { Link, useParams, useSearchParams } from 'react-router'
import { FavoriteButton, SaveMenu, STATUS_LABEL } from '../components/SaveMenu'
import { Art, Button, Empty, ErrorState, Field, Progress } from '../components/ui'
import { api } from '../lib/api'
import { ascending, episodeLabel } from '../lib/episodes'
import { keys, useLibraryItem, useSaveToLibrary, useTitle } from '../lib/hooks'
import type { BatchPackage, CreditPerson, LibraryStatus, MediaDetailResponse, SavableItem } from '../lib/types'
import { asMediaType, watchHref } from '../lib/util'

export const detailKey = (kind: string, source: string, url: string) => ['title', kind, source, url]

/** Kredit disusun seperti blok kredit di bagian bawah poster film. */
function BillingBlock({ credits }: { credits: CreditPerson[] }) {
  const groups = [
    { role: 'director', label: 'Sutradara' },
    { role: 'cast', label: 'Pemeran' },
    { role: 'character_va', label: 'Pengisi suara' },
  ]
  return (
    <dl className="billing">
      {groups.map(({ role, label }) => {
        const people = credits.filter((c) => c.role_type === role)
        if (!people.length) return null
        return (
          <div key={role}>
            <dt>{label}</dt>
            <dd>
              {people.map((p, i) => (
                <span key={`${p.name}-${i}`}>
                  <b>{p.name}</b>
                  {p.character && <i> sebagai {p.character}</i>}
                </span>
              ))}
            </dd>
          </div>
        )
      })}
    </dl>
  )
}

export function LinkGroups({ groups }: { groups: BatchPackage['qualities'] }) {
  return (
    <dl className="link-groups">
      {groups.map((g, i) => (
        <div key={`${g.quality}-${i}`}>
          <dt>{g.quality}</dt>
          <dd>
            {g.links.map((l) => (
              <a key={l.url} href={l.url} target="_blank" rel="noreferrer noopener" className="btn btn-secondary btn-sm">
                {l.host}
                <ExternalLink size={14} />
              </a>
            ))}
          </dd>
        </div>
      ))}
    </dl>
  )
}

function MyRecord({ item }: { item: SavableItem }) {
  const saved = useLibraryItem(item.media_id)
  const save = useSaveToLibrary()
  const [notes, setNotes] = useState<string | null>(null)
  return (
    <section className="record">
      <h2>Catatan saya</h2>
      <div className="record-fields">
        <Field label="Status">
          {(id) => (
            <select
              id={id}
              className="input"
              value={saved?.status ?? 'none'}
              onChange={(e) => save(item, { status: e.target.value as LibraryStatus })}
            >
              <option value="none">Belum ditandai</option>
              {Object.entries(STATUS_LABEL).map(([v, l]) => (
                <option key={v} value={v}>
                  {l}
                </option>
              ))}
            </select>
          )}
        </Field>
        <Field label="Nilai saya">
          {(id) => (
            <select
              id={id}
              className="input"
              value={saved?.user_rating ?? ''}
              onChange={(e) => e.target.value && save(item, { user_rating: Number(e.target.value) })}
            >
              <option value="" disabled>
                Belum dinilai
              </option>
              {Array.from({ length: 10 }, (_, i) => 10 - i).map((n) => (
                <option key={n} value={n}>
                  {n} dari 10
                </option>
              ))}
            </select>
          )}
        </Field>
        <Field label="Catatan">
          {(id) => (
            <textarea
              id={id}
              className="input"
              rows={2}
              value={notes ?? saved?.notes ?? ''}
              onChange={(e) => setNotes(e.target.value)}
              onBlur={() => {
                if (notes !== null && notes !== (saved?.notes ?? '')) save(item, { notes })
              }}
            />
          )}
        </Field>
      </div>
    </section>
  )
}

function Episodes({ detail, kind }: { detail: MediaDetailResponse; kind: string }) {
  const [newest, setNewest] = useState(false)
  const history = useQuery({
    queryKey: [...keys.history, 'all'],
    queryFn: () => api.history.list({ limit: 200 }),
  })
  const up = ascending(detail.episodes)
  const list = newest ? up.toReversed() : up
  return (
    <section>
      <header className="row section-head">
        <h2 className="grow">{detail.episodes.length} episode</h2>
        {detail.episodes.length > 1 && (
          <Button variant="quiet" icon={ArrowDownUp} onClick={() => setNewest(!newest)}>
            {newest ? 'Terbaru dulu' : 'Dari awal'}
          </Button>
        )}
      </header>
      <ol className="episodes">
        {list.map((e) => {
          const seen = history.data?.find((h) => h.media_id === detail.media_id && h.episode_id === e.episode_id)
          return (
            <li key={e.episode_id}>
              <Link
                title={e.title}
                to={watchHref({
                  kind,
                  source: detail.source_id,
                  url: detail.page_url,
                  mediaId: detail.media_id,
                  episodeId: e.episode_id,
                })}
              >
                <Play size={16} fill="currentColor" />
                <span className="grow">
                  <span className="clip block">{episodeLabel(e)}</span>
                  <span className="small muted">{seen?.is_completed ? 'Sudah ditonton' : e.released_at}</span>
                </span>
                {seen && seen.duration_ms > 0 && !seen.is_completed && (
                  <Progress value={seen.last_position_ms / seen.duration_ms} label="Progres episode" />
                )}
              </Link>
            </li>
          )
        })}
      </ol>
    </section>
  )
}

export function detailToSavable(d: MediaDetailResponse): SavableItem {
  return {
    media_id: d.media_id,
    media_type: asMediaType(d.category),
    source_id: d.source_id,
    title: d.raw_title,
    subtitle: d.metadata?.release_year ? String(d.metadata.release_year) : null,
    thumbnail_url: d.poster_url ?? d.metadata?.poster_url,
    page_url: d.page_url,
  }
}

export function TitlePage() {
  const { kind = 'movie' } = useParams()
  const [params] = useSearchParams()
  const source = params.get('source') ?? ''
  const url = params.get('url') ?? ''
  const q = useQuery({
    queryKey: detailKey(kind, source, url),
    queryFn: () => api.title.detail(kind, source, url),
    enabled: !!url,
  })
  useTitle(q.data?.raw_title)

  if (q.isPending)
    return (
      <div className="page">
        <div className="title-head" aria-hidden="true">
          <span className="skeleton tall" />
          <span className="skeleton title-skeleton" />
        </div>
        <p className="muted" role="status">
          Mengambil detail dari sumber...
        </p>
      </div>
    )
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />

  const d = q.data
  const m = d.metadata
  const item = detailToSavable(d)
  const synopsis = m?.overview ?? d.synopsis
  // Kusonime hanya menyediakan paket unduhan, tanpa halaman streaming.
  const batchOnly = d.batch_packages.length > 0 && !d.episodes.length
  const playable = !batchOnly && (d.episodes.length > 0 || kind !== 'anime')
  const first = ascending(d.episodes)[0]
  const facts = [
    m?.release_year,
    m?.genres.slice(0, 4).join(', '),
    m?.studios.slice(0, 2).join(', '),
  ].filter(Boolean)

  return (
    <div className="page title-page">
      {m?.backdrop_url && <img className="backdrop" src={m.backdrop_url} alt="" />}
      <div className="title-head">
        <Art src={item.thumbnail_url} title={d.raw_title} className="tall" eager />
        <div className="title-text">
          <h1>{d.raw_title}</h1>
          <p className="facts">
            {!!m?.rating && (
              <span className="rating nums">
                <Star size={16} fill="currentColor" />
                {m.rating.toLocaleString('id-ID', { maximumFractionDigits: 1 })}
              </span>
            )}
            {facts.map((f) => (
              <span key={String(f)}>{f}</span>
            ))}
          </p>
          {synopsis && <p className="synopsis">{synopsis}</p>}
          <div className="row wrap">
            {playable && (
              <Link
                className="btn btn-primary btn-lg"
                to={watchHref({
                  kind,
                  source: d.source_id,
                  url: d.page_url,
                  mediaId: d.media_id,
                  episodeId: first?.episode_id,
                })}
              >
                <Play size={20} fill="currentColor" />
                {first ? `Putar ${episodeLabel(first)}` : 'Putar'}
              </Link>
            )}
            {m?.trailer_youtube_id && (
              <a
                className="btn btn-secondary btn-lg"
                href={`https://www.youtube.com/watch?v=${m.trailer_youtube_id}`}
                target="_blank"
                rel="noreferrer noopener"
              >
                Trailer
                <ExternalLink size={16} />
              </a>
            )}
            <FavoriteButton item={item} />
            <SaveMenu item={item} />
          </div>
          {!!m?.credits.length && <BillingBlock credits={m.credits} />}
        </div>
      </div>

      {d.episodes.length > 0 && <Episodes detail={d} kind={kind} />}
      {batchOnly && (
        <section>
          <h2 className="section-head">Unduhan batch</h2>
          <p className="muted">Tautan dibuka di browser karena sebagian besar berupa arsip atau halaman host.</p>
          {d.batch_packages.map((b, i) => (
            <div key={`${b.title}-${i}`} className="batch">
              <h3>{b.title}</h3>
              <LinkGroups groups={b.qualities} />
            </div>
          ))}
        </section>
      )}
      {!playable && !batchOnly && (
        <Empty title="Belum ada episode">
          <p className="muted">Sumber belum merilis episode untuk judul ini.</p>
        </Empty>
      )}

      <MyRecord key={d.media_id} item={item} />

      {Object.keys(d.scraped_info).length > 0 && (
        <section>
          <h2 className="section-head">Info dari sumber</h2>
          <dl className="info-list">
            {Object.entries(d.scraped_info).map(([k, v]) => (
              <div key={k}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
          </dl>
        </section>
      )}
    </div>
  )
}
