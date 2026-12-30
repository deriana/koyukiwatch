import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { useSearchParams } from 'react-router'
import { GridSkeleton, MediaCard, SavedCard, TrackList } from '../components/cards'
import { SourceFilterBar } from '../components/SourceFilter'
import { Button, Chips, Empty, ErrorState } from '../components/ui'
import { api } from '../lib/api'
import { keys, useTitle } from '../lib/hooks'
import { KNOWN_SOURCES, normalizeMusicSource, sourceName } from '../lib/sources'
import { itemHref, localToSavable } from '../lib/util'
import { fromMusic } from '../player/PlayerContext'

const SCOPES = [
  { value: 'all', label: 'Semua' },
  { value: 'anime', label: 'Anime' },
  { value: 'film', label: 'Film & Series' },
  { value: 'music', label: 'Musik' },
  { value: 'local', label: 'File lokal' },
] as const
type Scope = (typeof SCOPES)[number]['value']

export function SearchPage() {
  const [params, setParams] = useSearchParams()
  const client = useQueryClient()
  const text = params.get('q') ?? ''
  const scope: Scope = SCOPES.find((s) => s.value === params.get('scope'))?.value ?? 'all'
  const source = params.get('source') ?? 'all'
  useTitle(text ? `Cari "${text}"` : 'Cari')

  const sourceMeta = source !== 'all' ? KNOWN_SOURCES[source] : undefined
  const want = (s: Scope) => {
    if (!text) return false
    if (scope !== 'all' && scope !== s) return false
    if (source === 'all' || !sourceMeta) return true
    if (s === 'anime') return sourceMeta.category === 'anime'
    if (s === 'film') return sourceMeta.category === 'movie'
    if (s === 'music') return sourceMeta.category === 'music'
    if (s === 'local') return sourceMeta.category === 'local'
    return true
  }

  const animeSource = sourceMeta?.category === 'anime' ? source : undefined
  const filmSource = sourceMeta?.category === 'movie' ? source : undefined
  const musicSource = sourceMeta?.category === 'music' ? normalizeMusicSource(source) : 'all'

  const anime = useQuery({
    queryKey: ['search', 'anime', text, animeSource ?? 'all'],
    queryFn: () => api.search(text, 'anime', 1, animeSource),
    enabled: want('anime'),
  })
  const film = useQuery({
    queryKey: ['search', 'movie', text, filmSource ?? 'all'],
    queryFn: () => api.search(text, 'movie', 1, filmSource),
    enabled: want('film'),
  })
  const music = useQuery({
    queryKey: ['music', 'search', text, musicSource],
    queryFn: () => api.music.search(text, musicSource),
    enabled: want('music'),
  })
  const local = useQuery({
    queryKey: [...keys.media, 'search', text],
    queryFn: () => api.local.list(undefined, text),
    enabled: want('local'),
  })

  // Engine mencatat kata kunci saat pencarian berjalan.
  const settled = [anime, film, music].some((q) => q.isSuccess)
  useEffect(() => {
    if (settled) void client.invalidateQueries({ queryKey: keys.searchHistory })
  }, [client, settled, text])

  if (!text)
    return (
      <Empty title="Mau cari apa?">
        <p className="muted">Ketik judul anime, film, lagu, atau nama artis di kolom atas.</p>
      </Empty>
    )

  const updateParams = (nextScope: Scope, nextSource: string) => {
    const out: Record<string, string> = { q: text }
    if (nextScope !== 'all') out.scope = nextScope
    if (nextSource !== 'all') out.source = nextSource
    setParams(out, { replace: true })
  }

  const filterCategory =
    scope === 'film'
      ? 'movie'
      : scope === 'anime'
        ? 'anime'
        : scope === 'music'
          ? 'music'
          : 'all'

  const grids = [
    { key: 'anime' as const, title: 'Anime', q: anime },
    { key: 'film' as const, title: 'Film & Series', q: film },
  ]
  const active = [anime, film, music, local].filter((q) => q.fetchStatus !== 'idle' || q.isFetched)
  const nothing =
    active.length > 0 && active.every((q) => q.isSuccess && (q.data as unknown[]).length === 0)
  const localItems = local.data?.map(localToSavable) ?? []

  return (
    <div className="page">
      <h1>Hasil untuk "{text}"</h1>
      <div className="stack-tight">
        <Chips
          label="Cakupan pencarian"
          value={scope}
          options={SCOPES}
          onChange={(s) => updateParams(s, 'all')}
        />
        {scope !== 'local' && (
          <SourceFilterBar
            category={filterCategory}
            useMusicKeys={scope === 'music'}
            value={source}
            onChange={(next) => updateParams(scope, next)}
            label="Filter hasil pencarian berdasarkan sumber scraping"
          />
        )}
      </div>

      {want('local') && localItems.length > 0 && (
        <section>
          <h2 className="section-head">File lokal</h2>
          <div className="grid">
            {localItems.map((i) => (
              <SavedCard key={i.media_id} item={i} siblings={localItems.filter((s) => !itemHref(s))} />
            ))}
          </div>
        </section>
      )}

      {want('music') && (music.isPending || music.isError || music.data.length > 0) && (
        <section>
          <h2 className="section-head">Lagu</h2>
          {music.isPending && <p className="muted">Mencari lagu...</p>}
          {music.isError && <ErrorState error={music.error} retry={() => void music.refetch()} />}
          {music.data && (
            <TrackList
              tracks={(scope === 'all' && source === 'all' ? music.data.slice(0, 6) : music.data).map(fromMusic)}
              durations={music.data.map((t) => t.duration_ms)}
            />
          )}
          {scope === 'all' && source === 'all' && music.data && music.data.length > 6 && (
            <button type="button" className="link muted" onClick={() => updateParams('music', 'all')}>
              Lihat semua lagu
            </button>
          )}
        </section>
      )}

      {grids.map(
        ({ key, title, q }) =>
          want(key) &&
          (q.isPending || q.isError || q.data.length > 0) && (
            <section key={key}>
              <h2 className="section-head">{title}</h2>
              {q.isPending && <GridSkeleton />}
              {q.isError && <ErrorState error={q.error} retry={() => void q.refetch()} />}
              {q.data && (
                <div className="grid">
                  {q.data.map((m, i) => (
                    <MediaCard key={`${m.media_id}-${i}`} card={m} />
                  ))}
                </div>
              )}
            </section>
          ),
      )}

      {nothing && (
        <Empty
          title={
            source === 'all'
              ? 'Tidak ada yang cocok'
              : `Tidak ada hasil dari ${sourceName(source)}`
          }
        >
          <p className="muted">
            {source === 'all'
              ? 'Coba judul aslinya, atau potong menjadi satu dua kata saja.'
              : 'Coba cari di semua sumber atau ganti kata kunci.'}
          </p>
          {source !== 'all' && (
            <Button onClick={() => updateParams(scope, 'all')}>Cari di semua sumber</Button>
          )}
        </Empty>
      )}
    </div>
  )
}
