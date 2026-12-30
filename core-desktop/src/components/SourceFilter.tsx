import { useQuery } from '@tanstack/react-query'
import { SlidersHorizontal } from 'lucide-react'
import { Link } from 'react-router'
import { api } from '../lib/api'
import { keys } from '../lib/hooks'
import { buildSourceOptions } from '../lib/sources'

interface SourceFilterBarProps {
  category: 'movie' | 'anime' | 'music' | 'remote' | 'all'
  value: string
  onChange: (next: string) => void
  useMusicKeys?: boolean
  optionsOverride?: readonly { value: string; label: string }[]
  label?: string
  showManageLink?: boolean
}

export function SourceFilterBar({
  category,
  value,
  onChange,
  useMusicKeys = false,
  optionsOverride,
  label = 'Filter sumber scraping',
  showManageLink = true,
}: SourceFilterBarProps) {
  const srcQ = useQuery({
    queryKey: keys.sources,
    queryFn: api.sources.list,
    staleTime: 60_000,
  })

  const options = optionsOverride ?? buildSourceOptions(srcQ.data, category, useMusicKeys)
  const activeValue = options.some((o) => o.value === value) ? value : 'all'

  return (
    <div className="source-filter-bar">
      <span className="source-filter-label">
        <SlidersHorizontal size={14} aria-hidden="true" />
        <span>Sumber</span>
      </span>
      <div className="chips" role="group" aria-label={label}>
        {options.map((o) => (
          <button
            key={o.value}
            type="button"
            className="chip"
            aria-pressed={o.value === activeValue}
            onClick={() => onChange(o.value)}
          >
            {o.label}
          </button>
        ))}
      </div>
      {showManageLink && (
        <Link to="/settings" className="source-manage-link small muted link">
          Kelola sumber
        </Link>
      )}
    </div>
  )
}
