import { useQuery, useQueryClient } from '@tanstack/react-query'
import {
  ArrowLeft,
  ArrowRight,
  Clapperboard,
  Folder,
  History,
  House,
  Library,
  Music2,
  Plus,
  Search,
  Settings,
  Tv,
  X,
} from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { NavLink, Outlet, useLocation, useNavigate, useNavigationType, useSearchParams } from 'react-router'
import { api } from '../lib/api'
import { keys, useAction, useHealth } from '../lib/hooks'
import { isTauri } from '../lib/util'
import { PlayerBar, YouTubeDock } from '../player/PlayerBar'
import { SidePanel } from '../player/SidePanel'
import { ProfileSwitcher } from './Profiles'
import { CollectionDialog } from './SaveMenu'
import { IconButton } from './ui'

const NAV = [
  { to: '/', label: 'Beranda', icon: House },
  { to: '/anime', label: 'Anime', icon: Tv },
  { to: '/film', label: 'Film & Series', icon: Clapperboard },
  { to: '/music', label: 'Musik', icon: Music2 },
  { to: '/local', label: 'File lokal', icon: Folder },
  { to: '/library', label: 'Perpustakaan', icon: Library },
]

function Sidebar() {
  const [creating, setCreating] = useState(false)
  const collections = useQuery({ queryKey: keys.collections, queryFn: api.collections.list })
  return (
    <div className="sidebar">
      <NavLink to="/" className="brand" aria-label="Core, ke beranda">
        <img src="/icon.svg" alt="" width={30} height={30} />
        Core
      </NavLink>
      <nav aria-label="Utama">
        {NAV.map(({ to, label, icon: Icon }) => (
          <NavLink key={to} to={to} end={to === '/'} className="nav-item">
            <Icon size={20} />
            {label}
          </NavLink>
        ))}
      </nav>
      <div className="side-collections">
        <div className="row">
          <h2 className="side-heading grow">Koleksi</h2>
          <IconButton icon={Plus} size={18} label="Koleksi baru" onClick={() => setCreating(true)} />
        </div>
        <ul>
          {collections.data?.map((c) => (
            <li key={c.collection_id}>
              <NavLink to={`/library/collection/${c.collection_id}`} className="nav-item nav-sub">
                <span className="clip grow">{c.name}</span>
                <span className="nums small">{c.item_count}</span>
              </NavLink>
            </li>
          ))}
        </ul>
        {collections.data?.length === 0 && (
          <p className="small side-hint">Kumpulkan lagu, film, dan anime dalam satu daftar.</p>
        )}
      </div>
      <NavLink to="/settings" className="nav-item">
        <Settings size={20} />
        Pengaturan
      </NavLink>
      {creating && <CollectionDialog onClose={() => setCreating(false)} />}
    </div>
  )
}

function SearchBox() {
  const [params] = useSearchParams()
  const { pathname } = useLocation()
  const navigate = useNavigate()
  const input = useRef<HTMLInputElement>(null)
  const [text, setText] = useState('')
  const [open, setOpen] = useState(false)
  const recent = useQuery({ queryKey: keys.searchHistory, queryFn: api.searchHistory.list })
  const remove = useAction((q: string) => api.searchHistory.remove(q), { refresh: [keys.searchHistory] })
  const current = pathname === '/search' ? (params.get('q') ?? '') : ''

  useEffect(() => setText(current), [current])
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        input.current?.select()
        input.current?.focus()
      }
    }
    addEventListener('keydown', onKey)
    return () => removeEventListener('keydown', onKey)
  }, [])

  const go = (q: string) => {
    if (!q.trim()) return
    // Pencarian dari halaman Anime/Film/Musik langsung memakai cakupan itu.
    const scope =
      pathname === '/search' ? params.get('scope') : pathname.match(/^\/(anime|film|music)/)?.[1]
    setOpen(false)
    input.current?.blur()
    void navigate(`/search?${new URLSearchParams({ q: q.trim(), ...(scope ? { scope } : {}) })}`)
  }
  const unique = [...new Set(recent.data?.map((r) => r.query))]

  return (
    <form
      role="search"
      className="search"
      onSubmit={(e) => {
        e.preventDefault()
        go(text)
      }}
      onBlur={(e) => !e.currentTarget.contains(e.relatedTarget) && setOpen(false)}
      onKeyDown={(e) => e.key === 'Escape' && setOpen(false)}
    >
      <Search size={18} aria-hidden="true" />
      <input
        ref={input}
        type="search"
        aria-label="Cari judul, lagu, atau artis"
        placeholder="Cari judul, lagu, atau artis"
        value={text}
        onFocus={() => setOpen(true)}
        onChange={(e) => {
          setText(e.target.value)
          setOpen(true)
        }}
      />
      <kbd>Ctrl K</kbd>
      {open && !text && unique.length > 0 && (
        <ul className="search-recent">
          {unique.map((q) => (
            <li key={q} className="row">
              <button type="button" className="menu-item grow" onClick={() => go(q)}>
                <History size={16} />
                <span className="clip">{q}</span>
              </button>
              <IconButton icon={X} size={15} label={`Hapus "${q}" dari riwayat`} onClick={() => remove.mutate(q)} />
            </li>
          ))}
        </ul>
      )}
    </form>
  )
}

function EngineNotice() {
  const health = useHealth()
  const client = useQueryClient()
  const wasDown = useRef(false)
  useEffect(() => {
    if (health.isError) wasDown.current = true
    else if (health.isSuccess && wasDown.current) {
      wasDown.current = false
      void client.invalidateQueries({ predicate: (q) => q.queryKey[0] !== 'health' })
    }
  }, [client, health.isError, health.isSuccess])
  if (!health.isError) return null
  return (
    <div className="engine-notice" role="alert">
      <strong>Engine lokal belum menyala.</strong>{' '}
      {isTauri ? (
        'Tutup lalu buka kembali aplikasi ini.'
      ) : (
        <>
          Jalankan <code>cargo run</code> di folder <code>core-rust\core-http</code>. Halaman ini tersambung sendiri
          setelahnya.
        </>
      )}
    </div>
  )
}

export function Shell() {
  const main = useRef<HTMLElement>(null)
  const navigate = useNavigate()
  const location = useLocation()
  const type = useNavigationType()
  const positions = useRef(new Map<string, number>())

  useLayoutEffect(() => {
    const el = main.current
    if (!el) return
    el.scrollTop = type === 'POP' ? (positions.current.get(location.key) ?? 0) : 0
    const save = () => positions.current.set(location.key, el.scrollTop)
    el.addEventListener('scroll', save, { passive: true })
    return () => el.removeEventListener('scroll', save)
  }, [location.key, type])

  return (
    <div className="shell">
      <a href="#main" className="skip">
        Langsung ke isi
      </a>
      <Sidebar />
      <div className="shell-main">
        <header className="topbar">
          <IconButton icon={ArrowLeft} label="Mundur" onClick={() => void navigate(-1)} />
          <IconButton icon={ArrowRight} label="Maju" onClick={() => void navigate(1)} />
          <SearchBox />
          <ProfileSwitcher />
        </header>
        <EngineNotice />
        <main id="main" ref={main} tabIndex={-1}>
          <Outlet />
        </main>
      </div>
      <SidePanel />
      <PlayerBar />
      <YouTubeDock />
    </div>
  )
}
