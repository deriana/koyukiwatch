import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Activity, CircleCheck, CircleX, Download, Lock, Pencil, Plus, RefreshCw, ShieldOff, Trash2, Upload } from 'lucide-react'
import { useRef, useState } from 'react'
import { Navigate, useParams } from 'react-router'
import { Avatar, AVATAR_COLORS, PinDialog, useSwitchProfile } from '../components/Profiles'
import { Button, Chips, Confirm, Dialog, Empty, ErrorState, Field, IconButton, Switch, Tabs } from '../components/ui'
import { api } from '../lib/api'
import { keys, useAction, useTitle } from '../lib/hooks'
import { sourceName } from '../lib/sources'
import type { ProfileInfo, ScrapingSource, SourcePingResult } from '../lib/types'
import { bytes, count } from '../lib/util'

const TABS = [
  { to: '/settings', label: 'Sumber', end: true },
  { to: '/settings/profiles', label: 'Profil' },
  { to: '/settings/storage', label: 'Penyimpanan' },
  { to: '/settings/backup', label: 'Cadangan' },
  { to: '/settings/metadata', label: 'Metadata' },
]

const CATEGORY: Record<string, string> = { anime: 'Anime', movie: 'Film & Series', film: 'Film & Series', music: 'Musik' }

function PingStatus({ ping }: { ping: SourcePingResult }) {
  return (
    <span className={`row small ${ping.reachable ? 'ok-text' : 'error-text'}`}>
      {ping.reachable ? <CircleCheck size={16} /> : <CircleX size={16} />}
      <span className="nums">
        {ping.reachable ? `Terhubung, ${count(ping.latency_ms)} ms` : (ping.error ?? 'Tidak menjawab')}
        {ping.http_status && !ping.reachable ? ` (HTTP ${ping.http_status})` : ''}
      </span>
    </span>
  )
}

function SourceRow({ s, ping }: { s: ScrapingSource; ping?: SourcePingResult }) {
  const [editing, setEditing] = useState(false)
  const [base, setBase] = useState(s.base_url)
  const [search, setSearch] = useState(s.search_path_template)
  const client = useQueryClient()
  const update = useAction((body: Parameters<typeof api.sources.update>[1]) => api.sources.update(s.source_id, body), {
    refresh: [keys.sources],
    done: 'Sumber diperbarui',
    onSuccess: () => {
      setEditing(false)
      // Halaman hasil scraping dari alamat lama tidak berlaku lagi.
      for (const k of ['home', 'anime', 'film', 'music', 'search', 'title', 'streams'])
        void client.invalidateQueries({ queryKey: [k] })
    },
  })
  const moved = ping?.redirected && ping.final_url ? new URL(ping.final_url).origin : null
  return (
    <li className="source">
      <div className="row">
        <span className="grow">
          <span className="block strong">
            {sourceName(s.source_id, s.base_url)}{' '}
            <span className="small muted">({s.source_id})</span>
          </span>
          <span className="small muted break">
            {CATEGORY[s.category] ?? s.category}, {s.base_url || 'alamat belum diisi'}
          </span>
        </span>
        {ping && s.is_enabled && <PingStatus ping={ping} />}
        <IconButton icon={Pencil} size={18} label={`Edit ${s.source_id}`} onClick={() => setEditing(!editing)} />
        <Switch
          hideLabel
          label={`Aktifkan ${s.source_id}`}
          checked={s.is_enabled}
          onChange={(v) => update.mutate({ is_enabled: v })}
        />
      </div>
      {moved && moved !== s.base_url.replace(/\/$/, '') && (
        <div className="row notice">
          <span className="grow">Sumber ini berpindah ke {moved}</span>
          <Button onClick={() => update.mutate({ base_url: moved })}>Pakai alamat baru</Button>
        </div>
      )}
      {editing && (
        <form
          className="stack source-form"
          onSubmit={(e) => {
            e.preventDefault()
            update.mutate({ base_url: base.trim(), search_path_template: search.trim() })
          }}
        >
          <Field label="Alamat dasar">
            {(id) => <input id={id} type="url" className="input" required value={base} onChange={(e) => setBase(e.target.value)} />}
          </Field>
          <Field label="Pola pencarian">
            {(id) => <input id={id} className="input" value={search} onChange={(e) => setSearch(e.target.value)} />}
          </Field>
          <div className="row">
            <Button type="submit" variant="primary" busy={update.isPending}>
              Simpan alamat
            </Button>
            <Button onClick={() => setEditing(false)}>Batal</Button>
          </div>
        </form>
      )}
    </li>
  )
}

const SOURCE_FILTERS = [
  { value: 'accessible', label: 'Bisa diakses' },
  { value: 'all', label: 'Semua server' },
  { value: 'broken', label: 'Bermasalah / Nonaktif' },
] as const

function Sources() {
  const q = useQuery({ queryKey: keys.sources, queryFn: api.sources.list })
  const ping = useQuery({ queryKey: ['ping'], queryFn: api.sources.ping, enabled: false, gcTime: 60_000 })
  const [filter, setFilter] = useState<(typeof SOURCE_FILTERS)[number]['value']>('accessible')
  const [config, setConfig] = useState('')
  const client = useQueryClient()
  const sync = useAction((u: string) => api.sources.sync(u), {
    refresh: [keys.sources],
    done: (r) => `Konfigurasi versi ${r.config_version} dipakai`,
  })
  const disableDead = useAction(
    async (ids: string[]) => {
      for (const id of ids) {
        await api.sources.update(id, { is_enabled: false })
      }
      return ids.length
    },
    {
      refresh: [keys.sources],
      done: (n) => `${n} server tidak bisa diakses telah dinonaktifkan`,
      onSuccess: () => {
        for (const k of ['home', 'anime', 'film', 'music', 'search', 'title', 'streams'])
          void client.invalidateQueries({ queryKey: [k] })
      },
    },
  )

  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />

  const sources = q.data ?? []
  const pingById = new Map((ping.data ?? []).map((p) => [p.source_id, p]))
  const isUnreachable = (s: ScrapingSource) => {
    if (!s.is_enabled) return true
    const p = pingById.get(s.source_id)
    return p ? !p.reachable : false
  }

  const deadEnabledIds = sources
    .filter((s) => s.is_enabled && pingById.get(s.source_id)?.reachable === false)
    .map((s) => s.source_id)

  const filtered = sources.filter((s) => {
    if (filter === 'all') return true
    if (filter === 'accessible') return !isUnreachable(s)
    return isUnreachable(s)
  })
  const hiddenCount = sources.length - filtered.length

  return (
    <>
      <div className="row wrap">
        <p className="muted grow measure">
          Situs sumber kadang berganti domain. Server nonaktif atau tidak merespons otomatis disembunyikan oleh filter.
        </p>
        <div className="row wrap">
          {deadEnabledIds.length > 0 && (
            <Button
              variant="danger"
              icon={ShieldOff}
              busy={disableDead.isPending}
              onClick={() => disableDead.mutate(deadEnabledIds)}
            >
              Nonaktifkan server mati ({deadEnabledIds.length})
            </Button>
          )}
          <Button variant="primary" icon={Activity} busy={ping.isFetching} onClick={() => void ping.refetch()}>
            Periksa koneksi
          </Button>
        </div>
      </div>

      <div className="row wrap">
        <Chips label="Filter server sumber" value={filter} options={SOURCE_FILTERS} onChange={setFilter} />
        {filter === 'accessible' && hiddenCount > 0 && (
          <span className="small muted nums">{hiddenCount} server bermasalah/nonaktif disembunyikan</span>
        )}
      </div>

      {ping.isError && <ErrorState error={ping.error} />}
      {q.isPending && <p className="muted" role="status">Memuat daftar sumber...</p>}
      {q.isSuccess && !filtered.length ? (
        <Empty title="Tidak ada server pada filter ini">
          <p className="muted">Ubah filter ke "Semua server" untuk melihat atau mengaktifkan kembali server lain.</p>
          <Button onClick={() => setFilter('all')}>Tampilkan semua server</Button>
        </Empty>
      ) : (
        <ul className="rows">
          {filtered.map((s) => (
            <SourceRow key={`${s.source_id}|${s.base_url}`} s={s} ping={pingById.get(s.source_id)} />
          ))}
        </ul>
      )}
      <form
        className="form-narrow"
        onSubmit={(e) => {
          e.preventDefault()
          if (config.trim()) sync.mutate(config.trim())
        }}
      >
        <h2>Sinkronkan dari URL</h2>
        <Field label="Alamat remote_config.json" hint="Mengganti alamat semua sumber sekaligus. Pakai hanya URL yang Anda percaya.">
          {(id) => (
            <div className="row">
              <input id={id} type="url" className="input grow" value={config} onChange={(e) => setConfig(e.target.value)} />
              <Button type="submit" icon={RefreshCw} busy={sync.isPending} disabled={!config.trim()}>
                Sinkronkan
              </Button>
            </div>
          )}
        </Field>
      </form>
    </>
  )
}

function ProfileDialog({ profile, onClose }: { profile?: ProfileInfo; onClose: () => void }) {
  const [name, setName] = useState(profile?.name ?? '')
  const [color, setColor] = useState(profile?.avatar_color ?? AVATAR_COLORS[0]!)
  const [pin, setPin] = useState('')
  const [clearPin, setClearPin] = useState(false)
  const [kids, setKids] = useState(profile?.is_kids ?? false)
  const save = useAction(
    () => {
      const body = { name: name.trim(), avatar_color: color, is_kids: kids }
      // PIN kosong berarti hapus PIN, jadi hanya dikirim saat memang diubah.
      const change = clearPin ? { pin: '' } : pin ? { pin } : {}
      return profile
        ? api.profiles.update(profile.profile_id, { ...body, ...change })
        : api.profiles.create({ ...body, ...(pin ? { pin } : {}) })
    },
    { refresh: [keys.profiles], done: (p) => `Profil ${p.name} disimpan`, onSuccess: onClose },
  )
  return (
    <Dialog title={profile ? `Edit ${profile.name}` : 'Profil baru'} onClose={onClose}>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault()
          if (name.trim()) save.mutate(undefined)
        }}
      >
        <Field label="Nama">
          {(id) => <input id={id} className="input" required autoFocus value={name} onChange={(e) => setName(e.target.value)} />}
        </Field>
        <fieldset className="swatches">
          <legend>Warna</legend>
          {AVATAR_COLORS.map((c, i) => (
            <label key={c} style={{ background: c }}>
              <input type="radio" name="color" value={c} checked={c === color} onChange={() => setColor(c)} />
              <span className="sr-only">Warna {i + 1}</span>
            </label>
          ))}
        </fieldset>
        <Field
          label={profile?.has_pin ? 'Ganti PIN' : 'PIN (opsional)'}
          hint="PIN mencegah salah masuk profil, bukan mengenkripsi datanya."
        >
          {(id) => (
            <input
              id={id}
              className="input"
              type="password"
              inputMode="numeric"
              autoComplete="new-password"
              disabled={clearPin}
              value={pin}
              onChange={(e) => setPin(e.target.value)}
            />
          )}
        </Field>
        {profile?.has_pin && <Switch checked={clearPin} onChange={setClearPin} label="Hapus PIN" />}
        <Switch checked={kids} onChange={setKids} label="Tandai sebagai profil anak" />
        <div className="dialog-actions">
          <Button onClick={onClose}>Batal</Button>
          <Button type="submit" variant="primary" busy={save.isPending} disabled={!name.trim()}>
            Simpan profil
          </Button>
        </div>
      </form>
    </Dialog>
  )
}

function Profiles() {
  const q = useQuery({ queryKey: keys.profiles, queryFn: api.profiles.list })
  const [editing, setEditing] = useState<ProfileInfo | 'new' | null>(null)
  const [asking, setAsking] = useState<ProfileInfo | null>(null)
  const [pinFor, setPinFor] = useState<ProfileInfo | null>(null)
  const change = useSwitchProfile()
  const client = useQueryClient()
  const remove = useAction(api.profiles.remove, {
    done: 'Profil dihapus',
    onSuccess: () => void client.resetQueries({ queryKey: keys.local }),
  })
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  return (
    <>
      <div className="row wrap">
        <p className="muted grow measure">Setiap profil punya koleksi, favorit, riwayat, antrean, dan folder sendiri.</p>
        <Button variant="primary" icon={Plus} onClick={() => setEditing('new')}>
          Profil baru
        </Button>
      </div>
      <ul className="rows">
        {q.data?.map((p) => (
          <li key={p.profile_id} className="row">
            <Avatar profile={p} />
            <span className="grow">
              <span className="block strong">{p.name}</span>
              <span className="small muted">
                {[p.is_active && 'Sedang dipakai', p.has_pin && 'Pakai PIN', p.is_kids && 'Profil anak']
                  .filter(Boolean)
                  .join(', ') || 'Tanpa PIN'}
              </span>
            </span>
            {!p.is_active && (
              <Button
                icon={p.has_pin ? Lock : undefined}
                onClick={() => (p.has_pin ? setPinFor(p) : change.mutate({ id: p.profile_id }))}
              >
                Pindah ke sini
              </Button>
            )}
            <IconButton icon={Pencil} size={18} label={`Edit ${p.name}`} onClick={() => setEditing(p)} />
            {p.profile_id !== 'default' && (
              <IconButton icon={Trash2} size={18} label={`Hapus ${p.name}`} onClick={() => setAsking(p)} />
            )}
          </li>
        ))}
      </ul>
      {editing && <ProfileDialog profile={editing === 'new' ? undefined : editing} onClose={() => setEditing(null)} />}
      {pinFor && <PinDialog profile={pinFor} onClose={() => setPinFor(null)} />}
      {asking && (
        <Confirm
          title={`Hapus profil ${asking.name}?`}
          body="Koleksi, favorit, riwayat, dan daftar folder profil ini hilang permanen. File media di disk tidak ikut terhapus."
          action="Hapus profil"
          onConfirm={() => remove.mutate(asking.profile_id)}
          onClose={() => setAsking(null)}
        />
      )}
    </>
  )
}

function Storage() {
  const q = useQuery({ queryKey: keys.storage, queryFn: api.storage.summary, staleTime: 0 })
  const clean = useAction(() => api.storage.clean(), {
    refresh: [keys.storage],
    done: (r) => `${r.expired_metadata_removed} cache kedaluwarsa dihapus`,
  })
  if (q.isPending) return <p className="muted">Menghitung pemakaian...</p>
  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  const s = q.data
  // Folder uploads masuk ke total, tetapi tidak dirinci oleh engine.
  const other = s.total_bytes - s.downloads_bytes - s.subtitles_bytes - s.db_bytes
  return (
    <>
      <p className="storage-total nums">{bytes(s.total_bytes)}</p>
      <dl className="info-list nums">
        <div>
          <dt>Unduhan</dt>
          <dd>
            {bytes(s.downloads_bytes)}, {count(s.downloads_count)} file
          </dd>
        </div>
        <div>
          <dt>Subtitle</dt>
          <dd>
            {bytes(s.subtitles_bytes)}, {count(s.subtitles_count)} file
          </dd>
        </div>
        <div>
          <dt>Basis data</dt>
          <dd>{bytes(s.db_bytes)}</dd>
        </div>
        {other > 0 && (
          <div>
            <dt>File yang disalin</dt>
            <dd>{bytes(other)}</dd>
          </div>
        )}
        <div>
          <dt>Cache metadata</dt>
          <dd>{count(s.metadata_cache_count)} judul</dd>
        </div>
        <div>
          <dt>Lirik offline</dt>
          <dd>{count(s.lyrics_cache_count)} lagu</dd>
        </div>
      </dl>
      <div>
        <Button icon={RefreshCw} busy={clean.isPending} onClick={() => clean.mutate(undefined)}>
          Bersihkan cache kedaluwarsa
        </Button>
        <p className="small muted hint">Unduhan, lirik, dan data profil tidak tersentuh.</p>
      </div>
    </>
  )
}

function Backup() {
  const client = useQueryClient()
  const picker = useRef<HTMLInputElement>(null)
  const [file, setFile] = useState<{ name: string; text: string } | null>(null)
  const [merge, setMerge] = useState(true)
  const save = useAction(async () => {
    const data = await api.backup.export()
    const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }))
    const a = document.createElement('a')
    a.href = url
    a.download = `koyukiwatch-cadangan-${new Date().toISOString().slice(0, 10)}.json`
    a.click()
    setTimeout(() => URL.revokeObjectURL(url), 10_000)
  }, { done: 'Cadangan disimpan ke folder unduhan' })
  const restore = useAction(() => api.backup.import(file!.text, merge), {
    refresh: [keys.sources, keys.home],
    done: (r) => `Dipulihkan: ${r.collections_imported} koleksi, ${r.library_imported} favorit, ${r.history_imported} riwayat`,
    onSuccess: () => {
      setFile(null)
      void client.resetQueries({ queryKey: keys.local })
    },
  })
  return (
    <div className="split">
      <section className="stack">
        <h2>Simpan cadangan</h2>
        <p className="muted">
          Berisi koleksi, favorit, riwayat, alamat sumber, dan pengaturan. File media dan kunci TMDB tidak ikut.
        </p>
        <div>
          <Button variant="primary" icon={Download} busy={save.isPending} onClick={() => save.mutate(undefined)}>
            Simpan cadangan
          </Button>
        </div>
      </section>
      <section className="stack">
        <h2>Pulihkan cadangan</h2>
        <p className="muted">Pilih file JSON yang disimpan dari KoyukiWatch di komputer atau TV lain.</p>
        <div>
          <Button icon={Upload} onClick={() => picker.current?.click()}>
            Pilih file cadangan
          </Button>
        </div>
        <input
          ref={picker}
          type="file"
          accept="application/json,.json"
          hidden
          onChange={(e) => {
            const f = e.target.files?.[0]
            if (f) void f.text().then((text) => setFile({ name: f.name, text }))
            e.target.value = ''
          }}
        />
      </section>
      {file && (
        <Dialog title="Pulihkan cadangan?" onClose={() => setFile(null)}>
          <p className="break">{file.name}</p>
          <Switch checked={merge} onChange={setMerge} label="Gabungkan dengan data sekarang" />
          <p className="muted">
            {merge ? 'Data yang ada tetap disimpan.' : 'Data yang ada sekarang akan diganti dan tidak bisa dikembalikan.'}
          </p>
          <div className="dialog-actions">
            <Button onClick={() => setFile(null)}>Batal</Button>
            <Button variant={merge ? 'primary' : 'danger'} busy={restore.isPending} onClick={() => restore.mutate(undefined)}>
              {merge ? 'Gabungkan' : 'Ganti semua data'}
            </Button>
          </div>
        </Dialog>
      )}
    </div>
  )
}

function Metadata() {
  const q = useQuery({
    queryKey: ['settings', 'tmdb'],
    // Hanya ada-tidaknya kunci yang disimpan di memori halaman.
    queryFn: () => api.settings.get('tmdb_api_key').then((r) => !!r.value),
  })
  const [key, setKey] = useState('')
  const client = useQueryClient()
  const save = useAction((v: string | null) => api.settings.set('tmdb_api_key', v), {
    done: 'Pengaturan disimpan',
    onSuccess: () => {
      setKey('')
      void client.invalidateQueries({ queryKey: ['settings', 'tmdb'] })
    },
  })
  return (
    <form
      className="form-narrow"
      onSubmit={(e) => {
        e.preventDefault()
        if (key.trim()) save.mutate(key.trim())
      }}
    >
      <h2>TMDB</h2>
      <p className="muted">
        Tidak wajib. Tanpa kunci, info film diambil dari IMDb dan TVMaze. Dengan kunci, sinopsis dan backdrop film
        biasanya lebih lengkap.
      </p>
      <Field label="Kunci API TMDB" hint={q.data ? 'Kunci sudah tersimpan di komputer ini.' : 'Belum ada kunci tersimpan.'}>
        {(id) => (
          <input
            id={id}
            type="password"
            autoComplete="off"
            className="input"
            value={key}
            onChange={(e) => setKey(e.target.value)}
          />
        )}
      </Field>
      <div className="row">
        <Button type="submit" variant="primary" busy={save.isPending} disabled={!key.trim()}>
          Simpan kunci
        </Button>
        {q.data && (
          <Button variant="danger" onClick={() => save.mutate(null)}>
            Hapus kunci
          </Button>
        )}
      </div>
    </form>
  )
}

export function SettingsPage() {
  useTitle('Pengaturan')
  const { section = 'sources' } = useParams()
  const body = {
    sources: <Sources />,
    profiles: <Profiles />,
    storage: <Storage />,
    backup: <Backup />,
    metadata: <Metadata />,
  }[section]
  if (!body) return <Navigate to="/settings" replace />
  return (
    <div className="page page-narrow">
      <h1>Pengaturan</h1>
      <Tabs items={TABS} label="Bagian pengaturan" />
      {body}
    </div>
  )
}
