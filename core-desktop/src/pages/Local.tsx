import { useQuery } from '@tanstack/react-query'
import { FolderOpen, FolderPlus, Pencil, RefreshCw, Sparkles, Trash2, Upload } from 'lucide-react'
import { useRef, useState } from 'react'
import { useSearchParams } from 'react-router'
import { GridSkeleton, SavedCard } from '../components/cards'
import { SaveMenu } from '../components/SaveMenu'
import { Button, Chips, Dialog, Empty, ErrorState, Field, IconButton, Progress, Switch } from '../components/ui'
import { api } from '../lib/api'
import { keys, useAction, useStored, useTitle } from '../lib/hooks'
import type { LocalMediaItem, UpdateLocalMediaInput } from '../lib/types'
import { bytes, dateOf, isTauri, localToSavable } from '../lib/util'

const TYPES = [
  { value: 'all', label: 'Semua' },
  { value: 'movie', label: 'Film' },
  { value: 'series', label: 'Series' },
  { value: 'anime', label: 'Anime' },
  { value: 'music', label: 'Musik' },
] as const

const TypeSelect = ({ id, value, onChange, auto }: { id: string; value: string; onChange: (v: string) => void; auto?: boolean }) => (
  <select id={id} className="input" value={value} onChange={(e) => onChange(e.target.value)}>
    {auto && <option value="auto">Deteksi otomatis</option>}
    {TYPES.slice(1).map((t) => (
      <option key={t.value} value={t.value}>
        {t.label}
      </option>
    ))}
  </select>
)

function FolderDialog({ onClose }: { onClose: () => void }) {
  const [path, setPath] = useState('')
  const [type, setType] = useState('auto')
  const [recursive, setRecursive] = useState(true)
  const [match, setMatch] = useState(true)
  const add = useAction(
    async () => {
      const f = await api.folders.add({ path: path.trim(), media_type: type, recursive })
      return api.folders.scan(f.folder_id, match)
    },
    {
      refresh: [keys.folders, keys.media],
      done: (r) => `${r.scanned_files} file ditemukan, ${r.matched_metadata} dikenali`,
      onSuccess: onClose,
    },
  )
  const browse = async () => {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const picked = await open({ directory: true })
    if (picked) setPath(picked)
  }
  return (
    <Dialog title="Tambah folder" onClose={onClose}>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault()
          if (path.trim()) add.mutate(undefined)
        }}
      >
        <Field label="Lokasi folder" hint={isTauri ? undefined : 'Salin alamat lengkapnya dari File Explorer.'}>
          {(id) => (
            <div className="row">
              <input
                id={id}
                className="input grow"
                required
                autoFocus
                placeholder="D:\Video\Anime"
                value={path}
                onChange={(e) => setPath(e.target.value)}
              />
              {isTauri && (
                <Button icon={FolderOpen} onClick={() => void browse()}>
                  Pilih
                </Button>
              )}
            </div>
          )}
        </Field>
        <Field label="Isi folder">{(id) => <TypeSelect id={id} value={type} onChange={setType} auto />}</Field>
        <Switch checked={recursive} onChange={setRecursive} label="Sertakan subfolder" />
        <Switch checked={match} onChange={setMatch} label="Cari poster dan sinopsis dari internet" />
        <div className="dialog-actions">
          <Button onClick={onClose}>Batal</Button>
          <Button type="submit" variant="primary" busy={add.isPending} disabled={!path.trim()}>
            {add.isPending ? 'Memindai' : 'Tambah dan pindai'}
          </Button>
        </div>
      </form>
    </Dialog>
  )
}

function EditDialog({ media, onClose }: { media: LocalMediaItem; onClose: () => void }) {
  const [form, setForm] = useState({
    title: media.title,
    media_type: media.media_type as string,
    artist: media.artist ?? '',
    album: media.album ?? '',
    episode_label: media.episode_label ?? '',
    release_year: media.release_year ? String(media.release_year) : '',
    poster_url: media.poster_url ?? '',
    overview: media.overview ?? '',
  })
  const [query, setQuery] = useState(media.clean_title)
  const set = (k: keyof typeof form) => (e: { target: { value: string } }) => setForm({ ...form, [k]: e.target.value })
  const save = useAction((b: UpdateLocalMediaInput) => api.local.update(media.local_id, b), {
    refresh: [keys.media],
    done: 'Perubahan disimpan',
    onSuccess: onClose,
  })
  const match = useAction(() => api.local.match(media.local_id, { query, media_type: form.media_type }), {
    refresh: [keys.media],
    done: (m) => (m.metadata_provider ? `Dikenali sebagai "${m.title}"` : 'Tidak ada yang cocok'),
    onSuccess: onClose,
  })
  const music = form.media_type === 'music'
  const text = (k: keyof typeof form, label: string, type = 'text') => (
    <Field label={label}>
      {(id) => <input id={id} type={type} className="input" value={form[k]} onChange={set(k)} />}
    </Field>
  )
  return (
    <Dialog title="Edit info file" onClose={onClose}>
      <div className="match-box">
        <Field label="Isi otomatis dari internet">
          {(id) => (
            <div className="row">
              <input id={id} className="input grow" value={query} onChange={(e) => setQuery(e.target.value)} />
              <Button icon={Sparkles} busy={match.isPending} disabled={!query.trim()} onClick={() => match.mutate(undefined)}>
                Cari
              </Button>
            </div>
          )}
        </Field>
      </div>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault()
          const { release_year, ...rest } = form
          save.mutate({ ...rest, ...(release_year ? { release_year: Number(release_year) } : {}) })
        }}
      >
        {text('title', 'Judul')}
        <div className="two">
          <Field label="Jenis">
            {(id) => <TypeSelect id={id} value={form.media_type} onChange={(v) => setForm({ ...form, media_type: v })} />}
          </Field>
          {text('release_year', 'Tahun', 'number')}
        </div>
        {music ? (
          <div className="two">
            {text('artist', 'Artis')}
            {text('album', 'Album')}
          </div>
        ) : (
          text('episode_label', 'Label episode')
        )}
        {text('poster_url', 'URL poster', 'url')}
        <Field label="Sinopsis">
          {(id) => <textarea id={id} className="input" rows={3} value={form.overview} onChange={set('overview')} />}
        </Field>
        <p className="small muted break">{media.file_path}</p>
        <div className="dialog-actions">
          <Button onClick={onClose}>Batal</Button>
          <Button type="submit" variant="primary" busy={save.isPending}>
            Simpan
          </Button>
        </div>
      </form>
    </Dialog>
  )
}

function DeleteDialog({ media, onClose }: { media: LocalMediaItem; onClose: () => void }) {
  const [file, setFile] = useState(false)
  const remove = useAction(() => api.local.remove(media.local_id, file), {
    refresh: [keys.media],
    done: file ? 'File dihapus dari disk' : 'Dihapus dari daftar',
    onSuccess: onClose,
  })
  return (
    <Dialog title={`Hapus "${media.title}"?`} onClose={onClose}>
      <p className="muted">
        {file
          ? `File ${media.file_name} akan dihapus permanen dari disk dan tidak bisa dikembalikan.`
          : 'File di disk tetap aman, hanya hilang dari daftar ini.'}
      </p>
      <Switch checked={file} onChange={setFile} label="Hapus juga file di disk" />
      <div className="dialog-actions">
        <Button onClick={onClose}>Batal</Button>
        <Button variant="danger" busy={remove.isPending} onClick={() => remove.mutate(undefined)}>
          {file ? 'Hapus file permanen' : 'Hapus dari daftar'}
        </Button>
      </div>
    </Dialog>
  )
}

function Folders() {
  const q = useQuery({ queryKey: keys.folders, queryFn: api.folders.list })
  const scan = useAction((id: string) => api.folders.scan(id, true), {
    refresh: [keys.folders, keys.media],
    done: (r) => `${r.scanned_files} file dipindai, ${r.pruned_missing} yang hilang dibersihkan`,
  })
  const remove = useAction(api.folders.remove, { refresh: [keys.folders], done: 'Folder tidak lagi dipantau' })
  if (!q.data?.length) return null
  return (
    <section>
      <h2 className="section-head">Folder yang dipantau</h2>
      <ul className="rows">
        {q.data.map((f) => (
          <li key={f.folder_id} className="row">
            <FolderOpen size={20} />
            <span className="grow">
              {/* Windows menambahkan awalan \\?\ pada path kanonik. */}
              <span className="clip block">{f.path.replace(/^\\\\\?\\/, '')}</span>
              <span className="small muted">
                {f.last_scanned_at ? `Dipindai ${dateOf(f.last_scanned_at)}` : 'Belum pernah dipindai'}
              </span>
            </span>
            <Button
              icon={RefreshCw}
              busy={scan.isPending && scan.variables === f.folder_id}
              disabled={scan.isPending}
              onClick={() => scan.mutate(f.folder_id)}
            >
              Pindai ulang
            </Button>
            <IconButton icon={Trash2} label={`Berhenti memantau ${f.path}`} onClick={() => remove.mutate(f.folder_id)} />
          </li>
        ))}
      </ul>
    </section>
  )
}

export function LocalPage() {
  useTitle('File lokal')
  const [params, setParams] = useSearchParams()
  const type = TYPES.find((t) => t.value === params.get('type'))?.value ?? 'all'
  const [adding, setAdding] = useState(false)
  const [editing, setEditing] = useState<LocalMediaItem | null>(null)
  const [deleting, setDeleting] = useState<LocalMediaItem | null>(null)
  const [match, setMatch] = useStored('core.upload-match', true)
  const [upload, setUpload] = useState<{ name: string; ratio: number; left: number } | null>(null)
  const [over, setOver] = useState(false)
  const picker = useRef<HTMLInputElement>(null)

  const q = useQuery({
    queryKey: [...keys.media, 'list', type],
    queryFn: () => api.local.list(type === 'all' ? undefined : type),
  })
  const send = useAction(
    async (files: File[]) => {
      try {
        for (const [i, f] of files.entries()) {
          const left = files.length - i - 1
          setUpload({ name: f.name, ratio: 0, left })
          await api.local.upload(f, { auto_match: match, media_type: type === 'all' ? undefined : type }, (ratio) =>
            setUpload({ name: f.name, ratio, left }),
          )
        }
      } finally {
        setUpload(null)
      }
      return files.length
    },
    { refresh: [keys.media, keys.storage], done: (n) => `${n} file ditambahkan` },
  )
  const items = q.data ?? []
  const songs = items.filter((m) => m.media_type === 'music').map(localToSavable)
  const total = items.reduce((n, m) => n + m.file_size_bytes, 0)

  return (
    <div
      className={`page ${over ? 'is-dropping' : ''}`}
      onDragOver={(e) => {
        if (!e.dataTransfer.types.includes('Files')) return
        e.preventDefault()
        setOver(true)
      }}
      onDragLeave={(e) => !e.currentTarget.contains(e.relatedTarget as Node) && setOver(false)}
      onDrop={(e) => {
        e.preventDefault()
        setOver(false)
        const files = [...e.dataTransfer.files]
        if (files.length && !send.isPending) send.mutate(files)
      }}
    >
      <header className="row wrap">
        <div className="grow">
          <h1>File lokal</h1>
          {items.length > 0 && (
            <p className="muted nums">
              {items.length} file, {bytes(total)}
            </p>
          )}
        </div>
        <Button icon={Upload} disabled={send.isPending} onClick={() => picker.current?.click()}>
          Salin file ke KoyukiWatch
        </Button>
        <Button icon={FolderPlus} variant="primary" onClick={() => setAdding(true)}>
          Tambah folder
        </Button>
        <input
          ref={picker}
          type="file"
          multiple
          hidden
          accept=".mp4,.mkv,.webm,.avi,.mov,.m4v,.mp3,.flac,.m4a,.wav,.ogg,.opus,.aac"
          onChange={(e) => {
            const files = [...(e.target.files ?? [])]
            if (files.length) send.mutate(files)
            e.target.value = ''
          }}
        />
      </header>

      {upload && (
        <div className="upload" role="status">
          <p className="clip">
            Menyalin {upload.name}
            {upload.left > 0 && `, ${upload.left} lagi menunggu`}
          </p>
          <Progress value={upload.ratio} label="Progres unggah" />
        </div>
      )}

      <div className="row wrap">
        <Chips
          label="Jenis file"
          value={type}
          options={TYPES}
          onChange={(t) => setParams(t === 'all' ? {} : { type: t }, { replace: true })}
        />
        <span className="grow" />
        <Switch checked={match} onChange={setMatch} label="Kenali file baru otomatis" />
      </div>

      {q.isPending && <GridSkeleton />}
      {q.isError && <ErrorState error={q.error} retry={() => void q.refetch()} />}
      {q.isSuccess && !items.length && (
        <Empty title="Belum ada file di sini">
          <p className="muted">
            Tambahkan folder video atau musik, atau seret file ke halaman ini. Poster, sinopsis, dan subtitle
            pendamping dikenali otomatis.
          </p>
          <Button variant="primary" icon={FolderPlus} onClick={() => setAdding(true)}>
            Tambah folder
          </Button>
        </Empty>
      )}
      <div className="grid">
        {items.map((m) => {
          const item = localToSavable(m)
          return (
            <SavedCard
              key={m.local_id}
              item={item}
              siblings={songs}
              badge={m.extension.toUpperCase()}
              actions={
                <>
                  <IconButton icon={Pencil} size={16} label={`Edit ${m.title}`} onClick={() => setEditing(m)} />
                  <IconButton icon={Trash2} size={16} label={`Hapus ${m.title}`} onClick={() => setDeleting(m)} />
                  <SaveMenu item={item} />
                </>
              }
            />
          )
        })}
      </div>
      <Folders />

      {adding && <FolderDialog onClose={() => setAdding(false)} />}
      {editing && <EditDialog media={editing} onClose={() => setEditing(null)} />}
      {deleting && <DeleteDialog media={deleting} onClose={() => setDeleting(null)} />}
    </div>
  )
}
