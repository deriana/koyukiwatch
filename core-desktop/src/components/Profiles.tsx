import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Check, ChevronDown, Lock, Settings } from 'lucide-react'
import { useState } from 'react'
import { useNavigate } from 'react-router'
import { api } from '../lib/api'
import { keys, messageOf, useAction } from '../lib/hooks'
import type { ProfileInfo } from '../lib/types'
import { usePlayer } from '../player/PlayerContext'
import { Button, Dialog, Field, Menu, MenuItem } from './ui'

export const AVATAR_COLORS = ['#e9a178', '#a9cf9a', '#8fc1d4', '#d7a3c4', '#f0b45c', '#b9b2e0']

export function Avatar({ profile }: { profile: Pick<ProfileInfo, 'name' | 'avatar_color'> }) {
  return (
    <span className="avatar" style={{ background: profile.avatar_color || AVATAR_COLORS[0] }} aria-hidden="true">
      {profile.name.trim().charAt(0).toUpperCase()}
    </span>
  )
}

/** Data lokal terisolasi per profil, jadi semuanya dimuat ulang setelah berpindah. */
export function useSwitchProfile(onDone?: () => void) {
  const client = useQueryClient()
  const { stop, setPanel } = usePlayer()
  return useAction(({ id, pin }: { id: string; pin?: string }) => api.profiles.switch(id, pin), {
    done: (p) => `Profil ${p.name} aktif`,
    onSuccess: () => {
      stop()
      setPanel(null)
      void client.resetQueries({ queryKey: keys.local })
      void client.invalidateQueries({ queryKey: keys.home })
      onDone?.()
    },
  })
}

export function PinDialog({ profile, onClose }: { profile: ProfileInfo; onClose: () => void }) {
  const [pin, setPin] = useState('')
  const change = useSwitchProfile(onClose)
  return (
    <Dialog title={`PIN untuk ${profile.name}`} onClose={onClose}>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault()
          change.mutate({ id: profile.profile_id, pin })
        }}
      >
        <Field label="PIN">
          {(id) => (
            <input
              id={id}
              className="input"
              type="password"
              inputMode="numeric"
              autoComplete="off"
              autoFocus
              value={pin}
              onChange={(e) => setPin(e.target.value)}
            />
          )}
        </Field>
        {change.isError && (
          <p role="alert" className="error-text small">
            {messageOf(change.error)}
          </p>
        )}
        <div className="dialog-actions">
          <Button onClick={onClose}>Batal</Button>
          <Button type="submit" variant="primary" busy={change.isPending} disabled={!pin}>
            Masuk
          </Button>
        </div>
      </form>
    </Dialog>
  )
}

export function ProfileSwitcher() {
  const q = useQuery({ queryKey: keys.profiles, queryFn: api.profiles.list })
  const [asking, setAsking] = useState<ProfileInfo | null>(null)
  const change = useSwitchProfile()
  const navigate = useNavigate()
  const active = q.data?.find((p) => p.is_active)
  if (!active) return null
  return (
    <>
      <Menu
        trigger={(p) => (
          <button type="button" className="profile-btn" aria-label={`Profil aktif: ${active.name}`} {...p}>
            <Avatar profile={active} />
            <span className="clip">{active.name}</span>
            <ChevronDown size={16} />
          </button>
        )}
      >
        {(close) => (
          <>
            {q.data?.map((p) => (
              <button
                key={p.profile_id}
                type="button"
                className="menu-item"
                onClick={() => {
                  close()
                  if (p.is_active) return
                  if (p.has_pin) setAsking(p)
                  else change.mutate({ id: p.profile_id })
                }}
              >
                <Avatar profile={p} />
                <span className="grow clip">{p.name}</span>
                {p.is_active ? <Check size={17} aria-label="Aktif" /> : p.has_pin && <Lock size={15} aria-label="Pakai PIN" />}
              </button>
            ))}
            <hr />
            <MenuItem
              icon={Settings}
              onClick={() => {
                close()
                void navigate('/settings/profiles')
              }}
            >
              Kelola profil
            </MenuItem>
          </>
        )}
      </Menu>
      {asking && <PinDialog profile={asking} onClose={() => setAsking(null)} />}
    </>
  )
}
