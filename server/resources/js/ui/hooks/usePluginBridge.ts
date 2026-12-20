import { usePluginTheme } from './usePluginTheme'
import { useEffect, useReducer, useRef, type RefObject } from 'react'

export type RemoteUiNode =
  | { kind: 'stack'; direction?: 'row' | 'column'; children: readonly RemoteUiNode[] }
  | { kind: 'text'; text: string; muted?: boolean; strong?: boolean }
  | { kind: 'badge'; label: string; tone?: 'success' | 'error' | 'warning' | 'neutral' }
  | { kind: 'button'; id: string; label: string; action: string; payload?: unknown; primary?: boolean }
  | { kind: 'metric'; label: string; value: string }
  | { kind: 'properties'; items: ReadonlyArray<{ label: string; value: string }> }
  | { kind: 'table'; columns: readonly string[]; rows: ReadonlyArray<readonly string[]> }

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function readString(value: unknown, fallback = ''): string {
  return typeof value === 'string' ? value : fallback
}

function readTone(value: unknown): 'success' | 'error' | 'warning' | 'neutral' {
  if (value === 'success' || value === 'error' || value === 'warning') return value
  return 'neutral'
}

export function parseUiNodes(raw: unknown): RemoteUiNode[] {
  if (!Array.isArray(raw)) return []
  const out: RemoteUiNode[] = []
  for (const item of raw) {
    const parsed = parseUiNode(item)
    if (parsed) out.push(parsed)
  }
  return out
}

function parseUiNode(raw: unknown): RemoteUiNode | null {
  if (!isRecord(raw)) return null
  const kind = raw.kind
  if (kind === 'text') {
    return { kind: 'text', text: readString(raw.text), muted: raw.muted === true, strong: raw.strong === true }
  }
  if (kind === 'badge') {
    return { kind: 'badge', label: readString(raw.label), tone: readTone(raw.tone) }
  }
  if (kind === 'button') {
    return {
      kind: 'button',
      id: readString(raw.id, readString(raw.action)),
      label: readString(raw.label),
      action: readString(raw.action),
      payload: raw.payload,
      primary: raw.primary === true,
    }
  }
  if (kind === 'metric') {
    return { kind: 'metric', label: readString(raw.label), value: readString(raw.value) }
  }
  if (kind === 'properties' && Array.isArray(raw.items)) {
    const items = raw.items
      .filter(isRecord)
      .map((pair) => ({ label: readString(pair.label), value: readString(pair.value) }))
    return { kind: 'properties', items }
  }
  if (kind === 'table' && Array.isArray(raw.columns) && Array.isArray(raw.rows)) {
    const columns = raw.columns.map((c) => readString(c))
    const rows = raw.rows
      .filter(Array.isArray)
      .map((row) => row.map((cell) => readString(cell)))
    return { kind: 'table', columns, rows }
  }
  if (kind === 'stack' && Array.isArray(raw.children)) {
    return {
      kind: 'stack',
      direction: raw.direction === 'row' ? 'row' : 'column',
      children: parseUiNodes(raw.children),
    }
  }
  return null
}

type WorkerState = {
  nodes: readonly RemoteUiNode[]
  busy: boolean
  error: string | null
}

type WorkerAction =
  | { type: 'start' }
  | { type: 'idle' }
  | { type: 'render'; nodes: readonly RemoteUiNode[] }
  | { type: 'error'; message: string }

function workerReducer(state: WorkerState, action: WorkerAction): WorkerState {
  switch (action.type) {
    case 'start':
      return { ...state, busy: true, error: null }
    case 'idle':
      return { ...state, busy: false }
    case 'render':
      return { nodes: action.nodes, busy: false, error: null }
    case 'error':
      return { ...state, busy: false, error: action.message }
  }
}

export function useRemoteUiWorker(
  scriptUrl: string | null,
  context: Record<string, unknown>,
  onAction: (action: string, payload: unknown) => Promise<unknown>,
) {
  const [state, dispatch] = useReducer(workerReducer, { nodes: [], busy: scriptUrl !== null, error: null })
  const workerRef = useRef<Worker | null>(null)
  const actionRef = useRef(onAction)
  const contextKey = JSON.stringify(context)

  useEffect(() => {
    actionRef.current = onAction
  }, [onAction])

  useEffect(() => {
    if (!scriptUrl || typeof Worker === 'undefined') {
      dispatch({ type: 'idle' })
      return
    }
    let alive = true
    let worker: Worker
    try {
      worker = new Worker(scriptUrl, { type: 'module' })
    } catch {
      dispatch({ type: 'error', message: 'Failed to start plugin worker' })
      return
    }
    workerRef.current = worker
    dispatch({ type: 'start' })
    worker.onmessage = (event: MessageEvent<unknown>) => {
      if (!alive || !isRecord(event.data)) return
      const msgType = readString(event.data.type)
      if (msgType === 'render') {
        dispatch({ type: 'render', nodes: parseUiNodes(event.data.nodes) })
      } else if (msgType === 'rpc') {
        const id = readString(event.data.id)
        const action = readString(event.data.action)
        void actionRef.current(action, event.data.payload).then(
          (result) => worker.postMessage({ type: 'rpc:result', id, ok: true, result }),
          (err: unknown) => worker.postMessage({ type: 'rpc:result', id, ok: false, error: String(err) }),
        )
      }
    }
    worker.onerror = () => {
      if (alive) dispatch({ type: 'error', message: 'Plugin worker error' })
    }
    worker.postMessage({ type: 'init', context: JSON.parse(contextKey) })
    return () => {
      alive = false
      workerRef.current = null
      worker.terminate()
    }
  }, [scriptUrl, contextKey])

  const sendEvent = (action: string, payload: unknown) => {
    workerRef.current?.postMessage({ type: 'event', action, payload })
  }

  return { nodes: state.nodes, busy: state.busy, error: state.error, sendEvent }
}

export function useCanvasBridge(
  iframeRef: RefObject<HTMLIFrameElement | null>,
  onRpc: (action: string, payload: unknown) => Promise<unknown>,
  onNavigate: (href: string) => void,
  onToast: (message: string) => void,
) {
  const rpcRef = useRef(onRpc)
  const navRef = useRef(onNavigate)
  const toastRef = useRef(onToast)

  useEffect(() => {
    rpcRef.current = onRpc
    navRef.current = onNavigate
    toastRef.current = onToast
  }, [onRpc, onNavigate, onToast])

  const pushTheme = usePluginTheme(iframeRef)

  useEffect(() => {
    const onMessage = (event: MessageEvent<unknown>) => {
      const target = iframeRef.current?.contentWindow
      if (!target || event.source !== target || !isRecord(event.data)) return
      const msgType = readString(event.data.type)
      if (msgType === 'acloud:ready') {
        pushTheme()
      } else if (msgType === 'acloud:toast') {
        const message = readString(event.data.message)
        if (message) toastRef.current(message)
      } else if (msgType === 'acloud:nav') {
        const href = readString(event.data.href)
        if (href.startsWith('/')) navRef.current(href)
      } else if (msgType === 'acloud:rpc') {
        const id = readString(event.data.id)
        const action = readString(event.data.action)
        void rpcRef.current(action, event.data.payload).then(
          (result) => target.postMessage({ type: 'acloud:rpc:result', id, ok: true, result }, '*'),
          (err: unknown) => target.postMessage({ type: 'acloud:rpc:result', id, ok: false, error: String(err) }, '*'),
        )
      }
    }
    window.addEventListener('message', onMessage)
    return () => window.removeEventListener('message', onMessage)
  }, [iframeRef, pushTheme])

  return { pushTheme }
}
