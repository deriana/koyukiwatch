import {
  useEffect,
  useId,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type ReactElement,
  type ReactNode,
} from 'react'
import { LoaderCircle, RotateCw, X, type LucideIcon } from 'lucide-react'
import { NavLink } from 'react-router'
import { messageOf } from '../lib/hooks'
import { hdImageUrl } from '../lib/util'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: 'primary' | 'secondary' | 'quiet' | 'danger'
  icon?: LucideIcon
  busy?: boolean
}

export function Button({
  variant = 'secondary',
  icon: Icon,
  busy,
  children,
  className = '',
  disabled,
  ...rest
}: ButtonProps) {
  return (
    <button
      type="button"
      className={`btn btn-${variant} ${className}`}
      disabled={disabled || busy}
      {...rest}
    >
      {busy ? <LoaderCircle size={18} className="spin" /> : Icon && <Icon size={18} />}
      {children}
    </button>
  )
}

export function IconButton({
  icon: Icon,
  label,
  active,
  size = 20,
  className = '',
  fill,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  icon: LucideIcon
  label: string
  active?: boolean
  size?: number
  fill?: boolean
}) {
  return (
    <button
      type="button"
      className={`icon-btn ${active ? 'is-active' : ''} ${className}`}
      aria-label={label}
      title={label}
      aria-pressed={active}
      {...rest}
    >
      <Icon size={size} fill={fill ? 'currentColor' : 'none'} />
    </button>
  )
}

export function Dialog({
  title,
  onClose,
  children,
}: {
  title: string
  onClose: () => void
  children: ReactNode
}) {
  const ref = useRef<HTMLDialogElement>(null)
  const id = useId()
  useEffect(() => {
    const el = ref.current
    el?.showModal()
    return () => el?.close()
  }, [])
  return (
    <dialog
      ref={ref}
      className="dialog"
      aria-labelledby={id}
      onCancel={(e) => {
        e.preventDefault()
        onClose()
      }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div className="dialog-body">
        <header className="row">
          <h2 id={id} className="grow">
            {title}
          </h2>
          <IconButton icon={X} label="Tutup" onClick={onClose} />
        </header>
        {children}
      </div>
    </dialog>
  )
}

export function Confirm({
  title,
  body,
  action,
  onConfirm,
  onClose,
}: {
  title: string
  body: ReactNode
  action: string
  onConfirm: () => void
  onClose: () => void
}) {
  return (
    <Dialog title={title} onClose={onClose}>
      <p className="muted">{body}</p>
      <div className="dialog-actions">
        <Button onClick={onClose}>Batal</Button>
        <Button
          variant="danger"
          onClick={() => {
            onConfirm()
            onClose()
          }}
        >
          {action}
        </Button>
      </div>
    </Dialog>
  )
}

/** Menu di top layer lewat Popover API, jadi tidak terpotong oleh rak yang bisa digulir. */
export function Menu({
  trigger,
  children,
}: {
  trigger: (props: { onClick: (e: React.MouseEvent) => void; 'aria-expanded': boolean }) => ReactElement
  children: (close: () => void) => ReactNode
}) {
  const [at, setAt] = useState<DOMRect | null>(null)
  const ref = useRef<HTMLDivElement>(null)
  const close = () => ref.current?.hidePopover()

  useEffect(() => {
    const el = ref.current
    if (!at || !el) return
    el.showPopover()
    const box = el.getBoundingClientRect()
    const below = at.bottom + 6
    el.style.left = `${Math.max(8, Math.min(at.left, innerWidth - box.width - 8))}px`
    el.style.top = `${below + box.height > innerHeight - 8 ? Math.max(8, at.top - box.height - 6) : below}px`
    el.querySelector<HTMLElement>('button, input, a')?.focus({ focusVisible: false } as FocusOptions)
  }, [at])

  return (
    <>
      {trigger({
        'aria-expanded': !!at,
        onClick: (e) => {
          e.preventDefault()
          e.stopPropagation()
          setAt(e.currentTarget.getBoundingClientRect())
        },
      })}
      {at && (
        <div
          ref={ref}
          popover="auto"
          className="menu"
          onToggle={(e) => (e as unknown as ToggleEvent).newState === 'closed' && setAt(null)}
          onClick={(e) => e.stopPropagation()}
        >
          {children(close)}
        </div>
      )}
    </>
  )
}

export function MenuItem({
  icon: Icon,
  children,
  checked,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { icon?: LucideIcon; checked?: boolean }) {
  return (
    <button type="button" className="menu-item" aria-pressed={checked} {...rest}>
      {Icon && <Icon size={17} />}
      <span className="grow clip">{children}</span>
    </button>
  )
}

export function Tabs({ items, label }: { items: { to: string; label: string; end?: boolean }[]; label: string }) {
  return (
    <nav className="tabs" aria-label={label}>
      {items.map((i) => (
        <NavLink key={i.to} to={i.to} end={i.end} className="tab">
          {i.label}
        </NavLink>
      ))}
    </nav>
  )
}

export function Chips<V extends string>({
  value,
  options,
  onChange,
  label,
}: {
  value: V
  options: readonly { value: V; label: string }[]
  onChange: (v: V) => void
  label: string
}) {
  return (
    <div className="chips" role="group" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          className="chip"
          aria-pressed={o.value === value}
          onClick={() => onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  )
}

export function Field({
  label,
  hint,
  children,
}: {
  label: string
  hint?: ReactNode
  children: (id: string) => ReactNode
}) {
  const id = useId()
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      {children(id)}
      {hint && <p className="small muted">{hint}</p>}
    </div>
  )
}

export function Switch({
  checked,
  onChange,
  label,
  hideLabel,
}: {
  checked: boolean
  onChange: (v: boolean) => void
  label: string
  hideLabel?: boolean
}) {
  return (
    <label className="switch">
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="switch-track" />
      <span className={hideLabel ? 'sr-only' : ''}>{label}</span>
    </label>
  )
}

export function Empty({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="empty">
      <h2>{title}</h2>
      {children}
    </div>
  )
}

export function ErrorState({ error, retry }: { error: unknown; retry?: () => void }) {
  return (
    <div className="empty" role="alert">
      <h2>Tidak bisa dimuat</h2>
      <p className="muted">{messageOf(error)}</p>
      {retry && (
        <Button icon={RotateCw} onClick={retry}>
          Coba lagi
        </Button>
      )}
    </div>
  )
}

/** Menampilkan gambar resolusi tinggi dengan fallback otomatis ke URL asli lalu judul. */
export function Art({
  src,
  title,
  className = '',
  eager,
  variant = 'poster',
}: {
  src: string | null | undefined
  title: string
  className?: string
  eager?: boolean
  variant?: 'poster' | 'backdrop'
}) {
  const raw = src?.trim() || null
  const hd = hdImageUrl(raw, variant)
  const [fallbackOf, setFallbackOf] = useState<string | null>(null)
  const [failedOf, setFailedOf] = useState<string | null>(null)

  const currentSrc =
    hd && failedOf !== raw ? (fallbackOf === hd && raw && raw !== hd ? raw : hd) : null

  return (
    <span className={`art ${className}`}>
      {currentSrc ? (
        <img
          src={currentSrc}
          alt=""
          loading={eager ? 'eager' : 'lazy'}
          fetchPriority={eager ? 'auto' : 'low'}
          decoding="async"
          onError={() => {
            if (currentSrc === hd && raw && raw !== hd) setFallbackOf(hd)
            else setFailedOf(raw)
          }}
        />
      ) : (
        <span className="art-blank" aria-hidden="true">
          {title}
        </span>
      )}
    </span>
  )
}

export function Progress({ value, label }: { value: number; label: string }) {
  const pct = Math.max(0, Math.min(100, value * 100))
  return (
    <span
      className="progress"
      role="progressbar"
      aria-label={label}
      aria-valuenow={Math.round(pct)}
      aria-valuemin={0}
      aria-valuemax={100}
    >
      <span style={{ width: `${pct}%` }} />
    </span>
  )
}
