import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { BrowserRouter, Navigate, Route, Routes } from 'react-router'
import '@fontsource-variable/sofia-sans'
import '@fontsource-variable/sofia-sans-extra-condensed'
import './styles/tokens.css'
import './styles/base.css'
import './styles/app.css'
import { Shell } from './components/Shell'
import { ToastProvider } from './components/Toast'
import { ApiError } from './lib/api'
import { AnimePage } from './pages/Anime'
import { ArtistPage } from './pages/Artist'
import { CollectionPage } from './pages/Collection'
import { FilmPage } from './pages/Film'
import { HomePage } from './pages/Home'
import { LibraryPage } from './pages/Library'
import { LocalPage } from './pages/Local'
import { LocalPlayPage } from './pages/LocalPlay'
import { MusicPage } from './pages/Music'
import { SearchPage } from './pages/Search'
import { SettingsPage } from './pages/Settings'
import { TitlePage } from './pages/Title'
import { WatchPage } from './pages/Watch'
import { PlayerProvider } from './player/PlayerContext'

const client = new QueryClient({
  defaultOptions: {
    queries: {
      // Halaman hasil scraping lambat dan jarang berubah; data lokal dibatalkan lewat mutasi.
      staleTime: 5 * 60_000,
      gcTime: 30 * 60_000,
      refetchOnWindowFocus: false,
      retry: (n, e) => n < 1 && e instanceof ApiError && e.code === 'UPSTREAM_NETWORK_ERROR',
    },
  },
})

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={client}>
      <ToastProvider>
        <PlayerProvider>
          <BrowserRouter>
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
          </BrowserRouter>
        </PlayerProvider>
      </ToastProvider>
    </QueryClientProvider>
  </StrictMode>,
)
