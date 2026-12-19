import { useEffect, useRef, type RefObject } from 'react'

type IncomingMessage =
  | { type: 'acloud:ready' }
  | { type: 'acloud:dirty'; dirty: boolean }
  | { type: 'acloud:save'; text: string }

type BridgeCallbacks = {
  onReady: () => void
  onDirty: (dirty: boolean) => void
  onSave: (text: string) => void
}

function parseIncoming(raw: unknown): IncomingMessage | null {
  if (typeof raw !== 'object' || raw === null) return null
  const kind = 'type' in raw ? raw.type : null
  if (kind === 'acloud:ready') return { type: 'acloud:ready' }
  if (kind === 'acloud:dirty' && 'dirty' in raw && typeof raw.dirty === 'boolean') {
    return { type: 'acloud:dirty', dirty: raw.dirty }
  }
  if (kind === 'acloud:save' && 'text' in raw && typeof raw.text === 'string') {
    return { type: 'acloud:save', text: raw.text }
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
      if (msg.type === 'acloud:ready') latest.current.onReady()
      else if (msg.type === 'acloud:dirty') latest.current.onDirty(msg.dirty)
      else if (msg.type === 'acloud:save') latest.current.onSave(msg.text)
    }
    window.addEventListener('message', onMessage)
    return () => window.removeEventListener('message', onMessage)
  }, [iframeRef])

  return {
    sendInit(payload: { name: string; mime: string; text: string; canEdit: boolean }) {
      iframeRef.current?.contentWindow?.postMessage({ type: 'acloud:init', ...payload }, '*')
    },
    requestSave() {
      iframeRef.current?.contentWindow?.postMessage({ type: 'acloud:request-save' }, '*')
    },
    notifySaved(revision: string) {
      iframeRef.current?.contentWindow?.postMessage({ type: 'acloud:saved', revision }, '*')
    },
  }
}
