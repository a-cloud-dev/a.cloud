import type { toast } from 'sonner'

type Toast = typeof toast
type Act = { label: string; run: () => void }
type Options = { action?: Act; second?: Act; tone?: 'neutral' | 'error'; durationMs?: number; id?: string }

let voice: Toast | null = null
let waiting: ((toast: Toast) => void)[] = []

export function speakThrough(toast: Toast): () => void {
  voice = toast
  const early = waiting
  waiting = []
  for (const say of early) say(toast)
  return () => {
    voice = null
  }
}

function withVoice(say: (toast: Toast) => void): void {
  if (voice) say(voice)
  else waiting.push(say)
}

export function dismissSnackbar(id?: string | number): void {
  withVoice((toast) => void toast.dismiss(id))
}

export function notify(message: string, options: Options = {}): void {
  const { action, second, id, tone = 'neutral', durationMs = action || second ? 8000 : 5000 } = options
  const settings = { id, duration: durationMs, action: action ? { label: action.label, onClick: action.run } : undefined, cancel: second ? { label: second.label, onClick: second.run } : undefined }
  withVoice((toast) => void (tone === 'error' ? toast.error(message, settings) : toast(message, settings)))
}

export function notifyError(message: string): void {
  notify(message, { tone: 'error', durationMs: 8000 })
}
