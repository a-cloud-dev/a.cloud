import { toast } from 'sonner'

type Options = { action?: { label: string; run: () => void }; tone?: 'neutral' | 'error'; durationMs?: number; id?: string }

export function dismissSnackbar(id?: string | number): void {
  toast.dismiss(id)
}

export function notify(message: string, options: Options = {}): void {
  const { action, id, tone = 'neutral', durationMs = action ? 8000 : 5000 } = options
  const settings = { id, duration: durationMs, action: action ? { label: action.label, onClick: action.run } : undefined }
  if (tone === 'error') toast.error(message, settings)
  else toast(message, settings)
}

export function notifyError(message: string): void {
  notify(message, { tone: 'error', durationMs: 8000 })
}
