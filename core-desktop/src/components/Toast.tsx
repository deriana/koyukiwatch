import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from 'react'
import { CircleCheck, TriangleAlert } from 'lucide-react'

type Tone = 'ok' | 'error'
const ToastContext = createContext<(text: string, tone?: Tone) => void>(() => {})
export const useToast = () => useContext(ToastContext)

/** Hanya satu toast yang tampil; pesan baru menggantikan yang lama. */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [toast, setToast] = useState<{ text: string; tone: Tone; id: number } | null>(null)
  const timer = useRef(0)

  const show = useCallback((text: string, tone: Tone = 'ok') => {
    clearTimeout(timer.current)
    setToast({ text, tone, id: Date.now() })
    timer.current = window.setTimeout(() => setToast(null), tone === 'error' ? 7000 : 3500)
  }, [])

  return (
    <ToastContext value={show}>
      {children}
      <div className="toast-region" role="status" aria-live="polite">
        {toast && (
          <div key={toast.id} className={`toast toast-${toast.tone}`}>
            {toast.tone === 'error' ? <TriangleAlert size={18} /> : <CircleCheck size={18} />}
            <span>{toast.text}</span>
          </div>
        )}
      </div>
    </ToastContext>
  )
}
