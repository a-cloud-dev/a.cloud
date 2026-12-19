import { useEffect, useRef, type RefObject } from 'react'

export type EditorExport =
  | { type: 'acloud:overleaf'; text: string }
  | { type: 'acloud:export-png'; bytes: ArrayBuffer }

type IncomingMessage =
  | EditorExport
  | { type: 'acloud:ready' }
  | { type: 'acloud:dirty'; dirty: boolean }
  | { type: 'acloud:save'; text: string }
  | { type: 'acloud:save-bytes'; bytes: ArrayBuffer }
  | { type: 'acloud:toast'; message: string }
  | { type: 'acloud:nav'; href: string }
  | { type: 'acloud:rpc'; id: string; action: string; payload: unknown }

type BridgeCallbacks = {
  onExport: (request: EditorExport) => void
  onReady: () => void
  onDirty: (dirty: boolean) => void
  onSaveText: (text: string) => void
  onSaveBytes: (bytes: ArrayBuffer) => void
  onRpc: (action: string, payload: unknown) => Promise<unknown>
  onToast: (message: string) => void
  onNavigate: (href: string) => void
}

const THEME_TOKENS = [
  '--color-background',
  '--color-foreground',
  '--color-primary',
  '--color-primary-foreground',
  '--color-muted',
  '--color-muted-foreground',
  '--color-border',
  '--color-sidebar',
] as const

function readThemeTokens(): Record<string, string> {
  const styles = getComputedStyle(document.documentElement)
  const out: Record<string, string> = {}
  for (const token of THEME_TOKENS) {
    out[token] = styles.getPropertyValue(token).trim()
  }
  return out
}

function parseIncoming(raw: unknown): IncomingMessage | null {
  if (typeof raw !== 'object' || raw === null || !('type' in raw)) return null
  const kind = raw.type
  if (kind === 'acloud:overleaf' && 'text' in raw && typeof raw.text === 'string') {
    return { type: kind, text: raw.text }
  }
  if (kind === 'acloud:export-png' && 'bytes' in raw && raw.bytes instanceof ArrayBuffer) {
    return { type: kind, bytes: raw.bytes }
  }
  if (kind === 'acloud:ready') return { type: 'acloud:ready' }
  if (kind === 'acloud:dirty' && 'dirty' in raw && typeof raw.dirty === 'boolean') {
    return { type: 'acloud:dirty', dirty: raw.dirty }
  }
  if (kind === 'acloud:save' && 'text' in raw && typeof raw.text === 'string') {
    return { type: 'acloud:save', text: raw.text }
  }
  if (kind === 'acloud:save-bytes' && 'bytes' in raw && raw.bytes instanceof ArrayBuffer) {
    return { type: 'acloud:save-bytes', bytes: raw.bytes }
  }
  if (kind === 'acloud:toast' && 'message' in raw && typeof raw.message === 'string') {
    return { type: 'acloud:toast', message: raw.message }
  }
  if (kind === 'acloud:nav' && 'href' in raw && typeof raw.href === 'string') {
    return { type: 'acloud:nav', href: raw.href }
  }
  if (kind === 'acloud:rpc' && 'id' in raw && typeof raw.id === 'string' && 'action' in raw && typeof raw.action === 'string') {
    const payload = 'payload' in raw ? raw.payload : {}
    return { type: 'acloud:rpc', id: raw.id, action: raw.action, payload }
  }
  return null
}

export function usePluginEditorBridge(
  iframeRef: RefObject<HTMLIFrameElement | null>,
  callbacks: BridgeCallbacks,
) {
  const latest = useRef(callbacks)
  useEffect(() => {
    latest.current = callbacks
  })

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const target = iframeRef.current?.contentWindow
      if (!target || event.source !== target) return
      const msg = parseIncoming(event.data)
      if (!msg) return
      if (msg.type === 'acloud:overleaf' || msg.type === 'acloud:export-png') {
        latest.current.onExport(msg)
      } else if (msg.type === 'acloud:ready') {
        target.postMessage({ type: 'acloud:theme', tokens: readThemeTokens() }, '*')
        latest.current.onReady()
      } else if (msg.type === 'acloud:dirty') {
        latest.current.onDirty(msg.dirty)
      } else if (msg.type === 'acloud:save') {
        latest.current.onSaveText(msg.text)
      } else if (msg.type === 'acloud:save-bytes') {
        latest.current.onSaveBytes(msg.bytes)
      } else if (msg.type === 'acloud:toast' && msg.message) {
        latest.current.onToast(msg.message)
      } else if (msg.type === 'acloud:nav' && msg.href.startsWith('/')) {
        latest.current.onNavigate(msg.href)
      } else if (msg.type === 'acloud:rpc') {
        void latest.current.onRpc(msg.action, msg.payload).then(
          (result) => target.postMessage({ type: 'acloud:rpc:result', id: msg.id, ok: true, result }, '*'),
          (err: unknown) => target.postMessage({ type: 'acloud:rpc:result', id: msg.id, ok: false, error: String(err) }, '*'),
        )
      }
    }
    window.addEventListener('message', onMessage)
    return () => window.removeEventListener('message', onMessage)
  }, [iframeRef])

  return {
    pushTheme() {
      iframeRef.current?.contentWindow?.postMessage({ type: 'acloud:theme', tokens: readThemeTokens() }, '*')
    },
    sendInit(payload: { exportFormat?: 'overleaf' | 'png'; name: string; mime: string; canEdit: boolean; bytes: ArrayBuffer; text?: string }) {
      const target = iframeRef.current?.contentWindow
      if (!target) return
      const copy = payload.bytes.slice(0)
      target.postMessage(
        { ...payload, type: 'acloud:init', bytes: copy },
        '*',
        [copy],
      )
    },
    requestSave() {
      iframeRef.current?.contentWindow?.postMessage({ type: 'acloud:request-save' }, '*')
    },
    notifySaveFailed() {
      iframeRef.current?.contentWindow?.postMessage({ type: 'acloud:save-failed' }, '*')
    },
    notifySaved(revision: string) {
      iframeRef.current?.contentWindow?.postMessage({ type: 'acloud:saved', revision }, '*')
    },
  }
}
