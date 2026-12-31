import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Bookmark, History, Menu as MenuIcon, Moon, Search, Settings, Sun, X } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { NavLink, Outlet, useLocation, useNavigate, useNavigationType, useSearchParams } from 'react-router'
import { api } from '../lib/api'
import { keys, useAction, useHealth } from '../lib/hooks'
import { useTheme } from '../lib/theme'
import { isTauri } from '../lib/util'
import { PlayerBar, YouTubeDock } from '../player/PlayerBar'
import { SidePanel } from '../player/SidePanel'
import { ProfileSwitcher } from './Profiles'
import { IconButton } from './ui'

const NAV = [
  { to: '/', label: 'Beranda' },
  { to: '/film', label: 'Film & Series' },
  { to: '/anime', label: 'Anime' },
  { to: '/music', label: 'Musik' },
  { to: '/local', label: 'File Lokal' },
]

export function SearchBox({
  onNavigate,
  variant = 'topbar',
  placeholder = 'Cari judul, film, anime, atau musik...',
}: {
  onNavigate?: () => void
  variant?: 'topbar' | 'hero'
  placeholder?: string
}) {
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
    const scope =
      pathname === '/search' ? params.get('scope') : pathname.match(/^\/(anime|film|music)/)?.[1]
    setOpen(false)
    input.current?.blur()
    onNavigate?.()
    void navigate(`/search?${new URLSearchParams({ q: q.trim(), ...(scope ? { scope } : {}) })}`)
  }
  const unique = [...new Set(recent.data?.map((r) => r.query))]

  return (
    <form
      role="search"
      className={variant === 'hero' ? 'kp-hero-search' : 'search'}
      onSubmit={(e) => {
        e.preventDefault()
        go(text)
      }}
      onBlur={(e) => !e.currentTarget.contains(e.relatedTarget) && setOpen(false)}
      onKeyDown={(e) => e.key === 'Escape' && setOpen(false)}
    >
      <Search size={16} aria-hidden="true" />
      <input
        ref={input}
        type="search"
        aria-label="Cari judul, lagu, atau artis"
        placeholder={placeholder}
        value={text}
        onFocus={() => setOpen(true)}
        onChange={(e) => {
          setText(e.target.value)
          setOpen(true)
        }}
      />
      <kbd aria-hidden="true">Ctrl K</kbd>
      {open && !text && unique.length > 0 && (
        <ul className="search-recent" aria-label="Pencarian terakhir">
          {unique.map((q) => (
            <li key={q} className="row">
              <button type="button" className="menu-item grow" onClick={() => go(q)}>
                <History size={15} aria-hidden="true" />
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
  const menuTriggerRef = useRef<HTMLButtonElement>(null)
  const location = useLocation()
  const type = useNavigationType()
  const positions = useRef(new Map<string, number>())
  const { theme, toggleTheme } = useTheme()
  const [scrolled, setScrolled] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)

  const isHome = location.pathname === '/'
  const hasHeroBanner =
    isHome || location.pathname.startsWith('/title/') || location.pathname.startsWith('/library')

  const scrolledRef = useRef(false)
  useLayoutEffect(() => {
    const el = main.current
    if (!el) return
    el.scrollTop = type === 'POP' ? (positions.current.get(location.key) ?? 0) : 0
    const initial = el.scrollTop > 24
    scrolledRef.current = initial
    setScrolled(initial)
    const onScroll = () => {
      positions.current.set(location.key, el.scrollTop)
      const next = el.scrollTop > 24
      if (next !== scrolledRef.current) {
        scrolledRef.current = next
        setScrolled(next)
      }
    }
    el.addEventListener('scroll', onScroll, { passive: true })
    return () => el.removeEventListener('scroll', onScroll)
  }, [location.key, type])

  useEffect(() => {
    setMenuOpen(false)
  }, [location.pathname])

  useEffect(() => {
    if (!menuOpen) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setMenuOpen(false)
        menuTriggerRef.current?.focus()
      }
    }
    addEventListener('keydown', onKey)
    return () => removeEventListener('keydown', onKey)
  }, [menuOpen])

  return (
    <div className="shell">
      <a href="#main" className="skip">
        Langsung ke isi
      </a>

      <header className={`topbar ${hasHeroBanner && !scrolled ? 'is-over-hero' : 'is-solid'}`}>
        <div className="topbar-inner">
          <div className="topbar-left">
            <NavLink to="/" className="brand" aria-label="KoyukiWatch, ke beranda">
              <span>KoyukiWatch</span>
            </NavLink>
          </div>

          <nav className="topnav" aria-label="Navigasi utama">
            {NAV.map(({ to, label }) => (
              <NavLink key={to} to={to} end={to === '/'} className="topnav-link">
                {label}
              </NavLink>
            ))}
          </nav>

          <div className="topbar-right">
            {!isHome && <SearchBox placeholder="Cari..." />}

            <NavLink to="/library" className="kp-watchlist-link">
              <Bookmark size={15} aria-hidden="true" />
              <span>Perpustakaan</span>
            </NavLink>

            <button
              type="button"
              className="icon-btn topbar-theme-btn"
              aria-label={theme === 'dark' ? 'Ganti ke mode terang' : 'Ganti ke mode gelap'}
              title={theme === 'dark' ? 'Mode terang' : 'Mode gelap'}
              aria-pressed={theme === 'dark'}
              onClick={toggleTheme}
            >
              {theme === 'dark' ? <Sun size={17} aria-hidden="true" /> : <Moon size={17} aria-hidden="true" />}
            </button>

            <NavLink
              to="/settings"
              className={({ isActive }) => `icon-btn topbar-settings-btn ${isActive ? 'is-active' : ''}`}
              aria-label="Pengaturan"
              title="Pengaturan"
            >
              <Settings size={17} aria-hidden="true" />
            </NavLink>

            <ProfileSwitcher />

            <button
              ref={menuTriggerRef}
              type="button"
              className="btn btn-quiet nav-menu-btn"
              aria-expanded={menuOpen}
              aria-controls="mobile-nav-drawer"
              aria-label={menuOpen ? 'Tutup menu navigasi' : 'Buka menu navigasi'}
              onClick={() => setMenuOpen((o) => !o)}
            >
              {menuOpen ? <X size={19} aria-hidden="true" /> : <MenuIcon size={19} aria-hidden="true" />}
              <span>Menu</span>
            </button>
          </div>
        </div>
      </header>

      {menuOpen && (
        <div
          className="nav-drawer-backdrop"
          onClick={() => {
            setMenuOpen(false)
            menuTriggerRef.current?.focus()
          }}
        >
          <nav
            id="mobile-nav-drawer"
            className="nav-drawer"
            aria-label="Navigasi seluler"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="nav-drawer-search">
              <SearchBox onNavigate={() => setMenuOpen(false)} />
            </div>
            <div className="nav-drawer-links">
              {[...NAV, { to: '/library', label: 'Perpustakaan' }].map(({ to, label }) => (
                <NavLink
                  key={to}
                  to={to}
                  end={to === '/'}
                  className="nav-drawer-link"
                  onClick={() => setMenuOpen(false)}
                >
                  {label}
                </NavLink>
              ))}
              <NavLink to="/settings" className="nav-drawer-link" onClick={() => setMenuOpen(false)}>
                Pengaturan
              </NavLink>
            </div>
          </nav>
        </div>
      )}

      <div className="shell-body">
        <div className="shell-main">
          <main id="main" ref={main} tabIndex={-1} className={hasHeroBanner ? 'has-hero' : ''}>
            <EngineNotice />
            <Outlet />
          </main>
          <PlayerBar />
        </div>
        <SidePanel />
      </div>
      <YouTubeDock />
    </div>
  )
}
