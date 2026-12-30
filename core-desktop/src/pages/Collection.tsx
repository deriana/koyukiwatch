import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ChevronDown, ChevronUp, GripVertical, Pencil, Play, Shuffle, Trash2, X } from 'lucide-react'
import { useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router'
import { Art, Button, Chips, Confirm, Dialog, Empty, ErrorState, Field, IconButton } from '../components/ui'
import { api } from '../lib/api'
import { keys, useAction, useTitle } from '../lib/hooks'
import { matchesSourceFilter, sourceName } from '../lib/sources'
import type { CollectionItemEntry, CollectionSummary } from '../lib/types'
import { itemHref, TYPE_LABEL } from '../lib/util'
import { fromSavable, usePlayer } from '../player/PlayerContext'

function RenameDialog({ c, onClose }: { c: CollectionSummary; onClose: () => void }) {
  const [name, setName] = useState(c.name)
  const [description, setDescription] = useState(c.description ?? '')
  const save = useAction(() => api.collections.update(c.collection_id, { name: name.trim(), description }), {
    refresh: [keys.collections],
    done: 'Koleksi diperbarui',
    onSuccess: onClose,
  })
  return (
    <Dialog title="Edit koleksi" onClose={onClose}>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault()
          if (name.trim()) save.mutate(undefined)
        }}
      >
        <Field label="Nama">
          {(id) => <input id={id} className="input" required value={name} onChange={(e) => setName(e.target.value)} />}
        </Field>
        <Field label="Deskripsi">
          {(id) => (
            <textarea id={id} className="input" rows={3} value={description} onChange={(e) => setDescription(e.target.value)} />
          )}
        </Field>
        <div className="dialog-actions">
          <Button onClick={onClose}>Batal</Button>
          <Button type="submit" variant="primary" busy={save.isPending} disabled={!name.trim()}>
            Simpan
          </Button>
        </div>
      </form>
    </Dialog>
  )
}

export function CollectionPage() {
  const { id = '' } = useParams()
  const client = useQueryClient()
  const navigate = useNavigate()
  const { playList } = usePlayer()
  const [editing, setEditing] = useState(false)
  const [asking, setAsking] = useState(false)
  const [dragged, setDragged] = useState<number | null>(null)
  const [source, setSource] = useState('all')

  const all = useQuery({ queryKey: keys.collections, queryFn: api.collections.list })
  const c = all.data?.find((x) => x.collection_id === id)
  const itemsKey = keys.collection(id)
  const q = useQuery({ queryKey: itemsKey, queryFn: () => api.collections.items(id) })
  useTitle(c?.name)

  const remove = useAction((mediaId: string) => api.collections.removeItem(id, mediaId), { refresh: [keys.collections] })
  const removeAll = useAction(() => api.collections.remove(id), {
    refresh: [keys.collections],
    done: 'Koleksi dihapus',
    onSuccess: () => void navigate('/library'),
  })
  const reorder = useAction((ids: string[]) => api.collections.reorder(id, ids), { refresh: [itemsKey] })

  const items = q.data ?? []
  const distinctSources = [...new Set(items.map((i) => i.source_id).filter(Boolean))]
  const sourceOptions = [
    { value: 'all', label: 'Semua sumber' },
    ...distinctSources.map((s) => ({ value: s, label: sourceName(s) })),
  ]
  const activeSource = sourceOptions.some((o) => o.value === source) ? source : 'all'
  const visibleItems = items.filter((i) => matchesSourceFilter(i.source_id, activeSource))
  const songs = visibleItems.filter((i) => i.media_type === 'music')
  const move = (from: number, to: number) => {
    if (to < 0 || to >= items.length || from === to) return
    const next = [...items]
    const [item] = next.splice(from, 1)
    if (item) next.splice(to, 0, item)
    client.setQueryData<CollectionItemEntry[]>(itemsKey, next)
    reorder.mutate(next.map((i) => i.media_id))
  }

  if (q.isError) return <ErrorState error={q.error} retry={() => void q.refetch()} />
  if (all.isSuccess && !c)
    return (
      <Empty title="Koleksi tidak ditemukan">
        <p className="muted">Mungkin sudah dihapus, atau milik profil lain.</p>
      </Empty>
    )
  return (
    <div className="page">
      <header className="row wrap">
        <div className="grow">
          <h1>{c?.name}</h1>
          <p className="muted">{c?.description || `${items.length} item`}</p>
        </div>
        {songs.length > 0 && (
          <>
            <Button variant="primary" icon={Play} onClick={() => playList(songs.map(fromSavable))}>
              Putar musiknya
            </Button>
            <Button
              icon={Shuffle}
              onClick={() =>
                playList(
                  songs
                    .map((s) => ({ s, r: Math.random() }))
                    .sort((a, b) => a.r - b.r)
                    .map(({ s }) => fromSavable(s)),
                )
              }
            >
              Acak
            </Button>
          </>
        )}
        <IconButton icon={Pencil} label="Edit koleksi" onClick={() => setEditing(true)} />
        <IconButton icon={Trash2} label="Hapus koleksi" onClick={() => setAsking(true)} />
      </header>

      {distinctSources.length > 1 && (
        <Chips
          label="Filter sumber item koleksi"
          value={activeSource}
          options={sourceOptions}
          onChange={setSource}
        />
      )}

      {q.isSuccess && !items.length && (
        <Empty title="Koleksi ini masih kosong">
          <p className="muted">Buka menu titik tiga di lagu, film, atau anime, lalu pilih koleksi ini.</p>
        </Empty>
      )}

      <ol className="rows">
        {visibleItems.map((i) => {
          const href = itemHref(i)
          const origIndex = items.findIndex((x) => x.media_id === i.media_id)
          const inner = (
            <>
              <span className="row-art">
                <Art src={i.thumbnail_url} title={i.title} />
              </span>
              <span className="grow">
                <span className="clip block strong">{i.title}</span>
                <span className="small muted">
                  {[sourceName(i.source_id), i.media_type === 'music' ? i.subtitle : TYPE_LABEL[i.media_type]]
                    .filter(Boolean)
                    .join(' • ')}
                </span>
              </span>
            </>
          )
          return (
            <li
              key={i.media_id}
              className={`row ${dragged === origIndex ? 'is-dragged' : ''}`}
              draggable={activeSource === 'all'}
              onDragStart={(e) => {
                e.dataTransfer.effectAllowed = 'move'
                setDragged(origIndex)
              }}
              onDragOver={(e) => dragged !== null && e.preventDefault()}
              onDrop={() => dragged !== null && move(dragged, origIndex)}
              onDragEnd={() => setDragged(null)}
            >
              <GripVertical size={18} className="grip" aria-hidden="true" />
              {href ? (
                <Link to={href} draggable={false} className="row grow row-link">
                  {inner}
                </Link>
              ) : (
                <button
                  type="button"
                  className="row grow row-link"
                  onClick={() => playList(songs.map(fromSavable), songs.indexOf(i))}
                >
                  {inner}
                </button>
              )}
              <IconButton
                icon={ChevronUp}
                size={18}
                label={`Naikkan ${i.title}`}
                disabled={activeSource !== 'all' || origIndex === 0}
                onClick={() => move(origIndex, origIndex - 1)}
              />
              <IconButton
                icon={ChevronDown}
                size={18}
                label={`Turunkan ${i.title}`}
                disabled={activeSource !== 'all' || origIndex === items.length - 1}
                onClick={() => move(origIndex, origIndex + 1)}
              />
              <IconButton icon={X} size={18} label={`Keluarkan ${i.title}`} onClick={() => remove.mutate(i.media_id)} />
            </li>
          )
        })}
      </ol>

      {editing && c && <RenameDialog c={c} onClose={() => setEditing(false)} />}
      {asking && (
        <Confirm
          title={`Hapus "${c?.name}"?`}
          body="Koleksi dan urutannya hilang permanen. Lagu, film, dan file di dalamnya tidak ikut terhapus."
          action="Hapus koleksi"
          onConfirm={() => removeAll.mutate(undefined)}
          onClose={() => setAsking(false)}
        />
      )}
    </div>
  )
}
