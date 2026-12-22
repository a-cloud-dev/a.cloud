import { useReducer } from 'react'
import type { PluginActionResponse } from '@/types/api'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { Skeleton } from '@/ui/Skeleton'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { parseUiNodes, type PluginUiNode } from '@/ui/hooks/usePluginBridge'
import { notify } from '@/ui/hooks/snackbar'
import { DeclarativeTree } from './DeclarativeTree'

type Props = {
  pluginId: string
  entry: string
  context: Record<string, unknown>
}

type SlotState = { busy: boolean; nodes: readonly PluginUiNode[] | null; error: string | null }
type SlotAction =
  | { type: 'start' }
  | { type: 'done'; nodes: readonly PluginUiNode[] | null }
  | { type: 'error'; message: string }

function slotReducer(state: SlotState, action: SlotAction): SlotState {
  switch (action.type) {
    case 'start':
      return { ...state, busy: true, error: null }
    case 'done':
      return { busy: false, nodes: action.nodes ?? state.nodes, error: null }
    case 'error':
      return { ...state, busy: false, error: action.message }
  }
}

export function DeclarativeSlot({ pluginId, entry, context }: Props) {
  const t = useT()
  const [state, dispatch] = useReducer(slotReducer, { busy: false, nodes: null, error: null })
  const actionName = entry || 'render'
  const key = `${pluginId}:${actionName}:${JSON.stringify(context)}`
  const initial = useAsyncResult<PluginActionResponse | null>(
    key,
    () => call<PluginActionResponse>('post', `/plugins/${encodeURIComponent(pluginId)}/action`, { action: actionName, payload: context }),
    null,
    0,
  )

  const handleAction = async (action: string, payload: unknown) => {
    dispatch({ type: 'start' })
    try {
      const response = await call<PluginActionResponse>('post', `/plugins/${encodeURIComponent(pluginId)}/action`, { action, payload })
      dispatch({ type: 'done', nodes: response.ui ? parseUiNodes(response.ui) : null })
      if (response.message) notify(response.message)
    } catch {
      dispatch({ type: 'error', message: t('shell.ai.failed') })
    }
  }

  if (initial === null && state.nodes === null) return <Skeleton className="h-16" />
  const nodes = state.nodes ?? parseUiNodes(initial?.ui ?? (initial?.data && typeof initial.data === 'object' && 'ui' in initial.data ? initial.data.ui : []))
  if (state.error) return <Callout tone="warning">{state.error}</Callout>
  if (nodes.length === 0) return <p className="text-xs text-muted-foreground">{t('shell.plugins.empty')}</p>
  return <DeclarativeTree nodes={nodes} busy={state.busy} onAction={(a, p) => void handleAction(a, p)} />
}
