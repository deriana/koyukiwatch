import { useQuery } from '@tanstack/react-query'
import { Check, Ellipsis, Heart, ListEnd, ListStart, Plus } from 'lucide-react'
import { useState } from 'react'
import { api } from '../lib/api'
import { keys, useAction, useLibraryItem, useSaveToLibrary } from '../lib/hooks'
import type { CollectionKind, LibraryStatus, MediaType, SavableItem } from '../lib/types'
import { usePlayer } from '../player/PlayerContext'
import { Button, Dialog, Field, IconButton, Menu, MenuItem } from './ui'

export const STATUS_LABEL: Record<Exclude<LibraryStatus, 'none'>, string> = {
  planned: 'Ingin ditonton',
  active: 'Sedang ditonton',
  completed: 'Selesai',
  on_hold: 'Ditunda',
  dropped: 'Berhenti',
}

const kindOf = (t: MediaType): CollectionKind =>
  t === 'music' ? 'music' : t === 'anime' ? 'anime' : t === 'local' ? 'mixed' : 'film'

export function FavoriteButton({ item, className }: { item: SavableItem; className?: string }) {
  const saved = useLibraryItem(item.media_id)
  const save = useSaveToLibrary()
  const on = !!saved?.is_favorite
  return (
    <IconButton
      icon={Heart}
      className={className}
      label={on ? 'Hapus dari favorit' : 'Tambah ke favorit'}
      active={on}
      fill={on}
      onClick={(e) => {
        e.preventDefault()
        save(item, { is_favorite: !on })
      }}
    />
  )
}

export function CollectionDialog({ item, onClose }: { item?: SavableItem; onClose: () => void }) {
  const [name, setName] = useState('')
  const [kind, setKind] = useState<CollectionKind>(item ? kindOf(item.media_type) : 'mixed')
  const create = useAction(
    async () => {
      const made = await api.collections.create({ name: name.trim(), kind })
      if (item) await api.collections.add(made.collection_id, item)
      return made
    },
    { refresh: [keys.collections], done: (c) => `Koleksi "${c.name}" dibuat`, onSuccess: onClose },
  )
  return (
    <Dialog title="Koleksi baru" onClose={onClose}>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault()
          if (name.trim()) create.mutate(undefined)
        }}
      >
        <Field label="Nama">
          {(id) => (
            <input id={id} className="input" autoFocus required value={name} onChange={(e) => setName(e.target.value)} />
          )}
        </Field>
        <Field label="Isi utama">
          {(id) => (
            <select id={id} className="input" value={kind} onChange={(e) => setKind(e.target.value as CollectionKind)}>
              <option value="mixed">Campuran</option>
              <option value="music">Musik</option>
              <option value="film">Film dan series</option>
              <option value="anime">Anime</option>
            </select>
          )}
        </Field>
        <div className="dialog-actions">
          <Button onClick={onClose}>Batal</Button>
          <Button type="submit" variant="primary" busy={create.isPending} disabled={!name.trim()}>
            Buat koleksi
          </Button>
        </div>
      </form>
    </Dialog>
  )
}

export function SaveMenu({ item, className }: { item: SavableItem; className?: string }) {
  const { enqueue } = usePlayer()
  const [creating, setCreating] = useState(false)
  return (
    <>
      <Menu
        trigger={(p) => (
          <IconButton icon={Ellipsis} label={`Opsi untuk ${item.title}`} className={className} {...p} />
        )}
      >
        {(close) => <SaveMenuBody item={item} close={close} enqueue={enqueue} onCreate={() => setCreating(true)} />}
      </Menu>
      {creating && <CollectionDialog item={item} onClose={() => setCreating(false)} />}
    </>
  )
}

function SaveMenuBody({
  item,
  close,
  enqueue,
  onCreate,
}: {
  item: SavableItem
  close: () => void
  enqueue: (item: SavableItem, mode: 'append' | 'play_next') => void
  onCreate: () => void
}) {
  const saved = useLibraryItem(item.media_id)
  const save = useSaveToLibrary()
  const collections = useQuery({ queryKey: keys.collections, queryFn: api.collections.list })
  const add = useAction((id: string) => api.collections.add(id, item), {
    refresh: [keys.collections],
    done: 'Ditambahkan ke koleksi',
  })
  const then = (fn: () => void) => () => {
    fn()
    close()
  }

  return (
    <>
      <MenuItem icon={ListStart} onClick={then(() => enqueue(item, 'play_next'))}>
        Putar setelah ini
      </MenuItem>
      <MenuItem icon={ListEnd} onClick={then(() => enqueue(item, 'append'))}>
        Tambah ke antrean
      </MenuItem>
      <MenuItem icon={Heart} onClick={then(() => save(item, { is_favorite: !saved?.is_favorite }))}>
        {saved?.is_favorite ? 'Hapus dari favorit' : 'Tambah ke favorit'}
      </MenuItem>
      {item.media_type !== 'music' && (
        <>
          <p className="menu-title">Status</p>
          {Object.entries(STATUS_LABEL).map(([value, label]) => {
            const on = saved?.status === value
            return (
              <MenuItem
                key={value}
                icon={on ? Check : undefined}
                checked={on}
                onClick={then(() => save(item, { status: on ? 'none' : (value as LibraryStatus) }))}
              >
                {label}
              </MenuItem>
            )
          })}
        </>
      )}
      <p className="menu-title">Koleksi</p>
      {collections.data?.map((c) => (
        <MenuItem key={c.collection_id} onClick={then(() => add.mutate(c.collection_id))}>
          {c.name}
        </MenuItem>
      ))}
      <MenuItem icon={Plus} onClick={then(onCreate)}>
        Koleksi baru
      </MenuItem>
    </>
  )
}
