import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { lazy, StrictMode, Suspense } from 'react'
import { createRoot } from 'react-dom/client'
import { BrowserRouter, Navigate, Route, Routes } from 'react-router'
import '@fontsource/inter/400.css'
import '@fontsource/inter/500.css'
import '@fontsource/inter/600.css'
import '@fontsource/inter/700.css'
import '@fontsource/inter/800.css'
import './styles/tokens.css'
import './styles/base.css'
import './styles/app.css'
import { Shell } from './components/Shell'
import { ToastProvider } from './components/Toast'
import { ApiError } from './lib/api'
import { ThemeProvider } from './lib/theme'
import { HomePage } from './pages/Home'
import { PlayerProvider } from './player/PlayerContext'

const AnimePage = lazy(() => import('./pages/Anime').then((m) => ({ default: m.AnimePage })))
const ArtistPage = lazy(() => import('./pages/Artist').then((m) => ({ default: m.ArtistPage })))
const CollectionPage = lazy(() => import('./pages/Collection').then((m) => ({ default: m.CollectionPage })))
const FilmPage = lazy(() => import('./pages/Film').then((m) => ({ default: m.FilmPage })))
const LibraryPage = lazy(() => import('./pages/Library').then((m) => ({ default: m.LibraryPage })))
const LocalPage = lazy(() => import('./pages/Local').then((m) => ({ default: m.LocalPage })))
const LocalPlayPage = lazy(() => import('./pages/LocalPlay').then((m) => ({ default: m.LocalPlayPage })))
const MusicPage = lazy(() => import('./pages/Music').then((m) => ({ default: m.MusicPage })))
const SearchPage = lazy(() => import('./pages/Search').then((m) => ({ default: m.SearchPage })))
const SettingsPage = lazy(() => import('./pages/Settings').then((m) => ({ default: m.SettingsPage })))
const TitlePage = lazy(() => import('./pages/Title').then((m) => ({ default: m.TitlePage })))
const WatchPage = lazy(() => import('./pages/Watch').then((m) => ({ default: m.WatchPage })))

const client = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 5 * 60_000,
      gcTime: 30 * 60_000,
      refetchOnWindowFocus: false,
      retry: (n, e) => n < 1 && e instanceof ApiError && e.code === 'UPSTREAM_NETWORK_ERROR',
    },
  },
})

function RouteFallback() {
  return (
    <div className="page" role="status">
      <p className="muted">Memuat halaman...</p>
    </div>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ThemeProvider>
      <QueryClientProvider client={client}>
        <ToastProvider>
          <PlayerProvider>
            <BrowserRouter>
              <Suspense fallback={<RouteFallback />}>
                <Routes>
                  <Route path="/watch/:kind" element={<WatchPage />} />
                  <Route path="/local/play/:id" element={<LocalPlayPage />} />
                  <Route element={<Shell />}>
                    <Route index element={<HomePage />} />
                    <Route path="/anime/*" element={<AnimePage />} />
                    <Route path="/film/*" element={<FilmPage />} />
                    <Route path="/title/:kind" element={<TitlePage />} />
                    <Route path="/music" element={<MusicPage />} />
                    <Route path="/music/artist/:name" element={<ArtistPage />} />
                    <Route path="/local" element={<LocalPage />} />
                    <Route path="/library/collection/:id" element={<CollectionPage />} />
                    <Route path="/library/:section?" element={<LibraryPage />} />
                    <Route path="/search" element={<SearchPage />} />
                    <Route path="/settings/:section?" element={<SettingsPage />} />
                    <Route path="*" element={<Navigate to="/" replace />} />
                  </Route>
                </Routes>
              </Suspense>
            </BrowserRouter>
          </PlayerProvider>
        </ToastProvider>
      </QueryClientProvider>
    </ThemeProvider>
  </StrictMode>,
)
