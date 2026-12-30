import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useState } from 'react'
import { useToast } from '../components/Toast'
import { api } from './api'
import type { LibraryItem, SavableItem, UpsertLibraryInput } from './types'

/**
 * Semua data yang terisolasi per profil memakai awalan 'local',
 * sehingga pergantian profil cukup membatalkan satu awalan ini (ditambah Home).
 */
export const keys = {
  home: ['home'] as const,
  health: ['health'] as const,
  sources: ['sources'] as const,
  local: ['local'] as const,
  library: ['local', 'library'] as const,
  collections: ['local', 'collections'] as const,
  collection: (id: string) => ['local', 'collections', id] as const,
  history: ['local', 'history'] as const,
  queue: ['local', 'queue'] as const,
  downloads: ['local', 'downloads'] as const,
  folders: ['local', 'folders'] as const,
  media: ['local', 'media'] as const,
  storage: ['local', 'storage'] as const,
  profiles: ['local', 'profiles'] as const,
  searchHistory: ['local', 'search-history'] as const,
}

export const messageOf = (e: unknown) => {
  if (!(e instanceof Error)) return 'Terjadi kesalahan.'
  // Engine memakai kode INVALID_CONFIG untuk PIN salah, jadi hanya teksnya yang bisa dikenali.
  return e.message.includes('Invalid profile PIN') ? 'PIN salah. Coba lagi.' : e.message
}

/** Mutasi yang menyegarkan query terkait dan melaporkan hasilnya lewat toast. */
export function useAction<A, R>(
  fn: (arg: A) => Promise<R>,
  opts: {
    refresh?: readonly (readonly string[])[]
    done?: string | ((result: R, arg: A) => string | undefined)
    onSuccess?: (result: R, arg: A) => void
  } = {},
) {
  const client = useQueryClient()
  const toast = useToast()
  return useMutation({
    mutationFn: fn,
    onSuccess: (result, arg) => {
      for (const queryKey of opts.refresh ?? []) void client.invalidateQueries({ queryKey })
      const text = typeof opts.done === 'function' ? opts.done(result, arg) : opts.done
      if (text) toast(text)
      opts.onSuccess?.(result, arg)
    },
    onError: (e) => toast(messageOf(e), 'error'),
  })
}

export const useHealth = () =>
  useQuery({
    queryKey: keys.health,
    queryFn: api.health,
    refetchInterval: (q) => (q.state.status === 'error' ? 3000 : 30000),
    retry: false,
  })

export function useLibrary() {
  return useQuery({ queryKey: keys.library, queryFn: api.library.list })
}

export function useLibraryItem(mediaId: string | undefined): LibraryItem | undefined {
  return useLibrary().data?.find((i) => i.media_id === mediaId)
}

/**
 * PUT menimpa status, rating, dan catatan, jadi nilai lama selalu ikut dikirim
 * agar menekan satu tombol tidak menghapus isian lain.
 */
export function useSaveToLibrary() {
  const { data } = useLibrary()
  const action = useAction((body: UpsertLibraryInput) => api.library.save(body), {
    refresh: [keys.library],
  })
  const { mutate } = action
  return useCallback(
    (item: SavableItem, change: Partial<UpsertLibraryInput>) => {
      const old = data?.find((i) => i.media_id === item.media_id)
      mutate({
        media_id: item.media_id,
        media_type: item.media_type,
        source_id: item.source_id,
        title: item.title,
        subtitle: item.subtitle,
        thumbnail_url: item.thumbnail_url,
        page_url: item.page_url,
        status: old?.status ?? 'none',
        is_favorite: old?.is_favorite ?? false,
        user_rating: old?.user_rating,
        notes: old?.notes,
        ...change,
      })
    },
    [data, mutate],
  )
}

export function useDownloads() {
  return useQuery({
    queryKey: keys.downloads,
    queryFn: api.downloads.list,
    refetchInterval: (q) =>
      q.state.data?.some((d) => d.status === 'queued' || d.status === 'downloading') ? 1000 : false,
  })
}

export function useTitle(title: string | undefined) {
  useEffect(() => {
    document.title = title ? `${title} | nahiwatch` : 'nahiwatch'
  }, [title])
}

export function useStored<V>(key: string, initial: V) {
  const [value, setValue] = useState<V>(() => {
    try {
      const raw = localStorage.getItem(key)
      return raw === null ? initial : (JSON.parse(raw) as V)
    } catch {
      return initial
    }
  })
  useEffect(() => localStorage.setItem(key, JSON.stringify(value)), [key, value])
  return [value, setValue] as const
}
