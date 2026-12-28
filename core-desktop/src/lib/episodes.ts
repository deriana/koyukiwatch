import type { EpisodeEntry } from './types'

export function episodeNumber(title: string) {
  const labelled = title.match(/\beps?(?:isode|s)?\.?\s*(\d+(?:\.\d+)?)/i)?.[1]
  return labelled === undefined ? null : Number(labelled)
}

/** Label pendek; judul dari sumber biasanya mengulang nama serialnya. */
export function episodeLabel(e: Pick<EpisodeEntry, 'title'>) {
  const n = episodeNumber(e.title)
  if (n === null) return e.title
  // Hanya bentuk ringkas seperti "S2 Eps4"; "Season 3" sudah menjadi bagian judul serialnya.
  const season = e.title.match(/\bs(\d+)\s*(?=eps?)/i)?.[1]
  return season ? `S${season} Episode ${n}` : `Episode ${n}`
}

/** Sumber anime mendaftar episode terbaru lebih dulu; tonton berurutan butuh urutan naik. */
export function ascending(episodes: EpisodeEntry[]) {
  const first = episodeNumber(episodes[0]?.title ?? '')
  const last = episodeNumber(episodes.at(-1)?.title ?? '')
  return first !== null && last !== null && first > last ? episodes.toReversed() : episodes
}
