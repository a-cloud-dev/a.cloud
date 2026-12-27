import type { AiBlock, AiChatResponse, AiImageAttachment, AiNotice, AiPendingAction, AiStreamEvent, AiTold, AiToolTrace } from '@/types/api'

export type Entry = {
  id: string
  role: 'user' | 'assistant'
  content: string
  notice: AiNotice | null
  traces: readonly AiToolTrace[]
  pending: readonly AiPendingAction[]
  images: readonly AiImageAttachment[]
  blocks: readonly AiBlock[]
  resolved: Readonly<Record<string, { ok: boolean; told: AiTold }>>
}

type State = {
  draft: string
  busy: boolean
  confirming: string | null
  error: string | null
  entries: readonly Entry[]
}

type Action =
  | { type: 'draft'; text: string }
  | { type: 'send'; userEntry: Entry; assistantEntry: Entry }
  | { type: 'streamEvent'; entryId: string; event: AiStreamEvent }
  | { type: 'reply'; entryId: string; response: AiChatResponse }
  | { type: 'error'; message: string }
  | { type: 'confirmStart'; token: string }
  | { type: 'confirmDone'; entryId: string; token: string; ok: boolean; told: AiTold; images: readonly AiImageAttachment[]; blocks: readonly AiBlock[] }
  | { type: 'clear' }

export const INITIAL_AI_STATE: State = { draft: '', busy: false, confirming: null, error: null, entries: [] }

function patchEntry(entries: readonly Entry[], id: string, fn: (entry: Entry) => Entry): readonly Entry[] {
  return entries.map((entry) => (entry.id === id ? fn(entry) : entry))
}

function applyStreamEvent(state: State, entryId: string, event: AiStreamEvent): State {
  switch (event.event) {
    case 'delta':
      return { ...state, entries: patchEntry(state.entries, entryId, (e) => ({ ...e, content: `${e.content}${event.text}` })) }
    case 'trace':
      return { ...state, entries: patchEntry(state.entries, entryId, (e) => ({ ...e, traces: [...e.traces, event.trace] })) }
    case 'block':
      return { ...state, entries: patchEntry(state.entries, entryId, (e) => ({ ...e, blocks: [...e.blocks, event.block] })) }
    case 'pending':
      return { ...state, entries: patchEntry(state.entries, entryId, (e) => ({ ...e, pending: [...e.pending, event.action] })) }
    case 'image':
      return { ...state, entries: patchEntry(state.entries, entryId, (e) => ({ ...e, images: [...e.images, event.image] })) }
    case 'done':
      return {
        ...state,
        busy: false,
        entries: patchEntry(state.entries, entryId, (e) => ({
          ...e,
          content: event.response.reply,
          notice: event.response.notice,
          traces: event.response.toolCalls,
          pending: event.response.pendingActions,
          images: event.response.images,
          blocks: event.response.blocks,
        })),
      }
    case 'error':
      return { ...state, busy: false, error: event.message }
  }
}

export function aiReducer(state: State, action: Action): State {
  switch (action.type) {
    case 'draft':
      return { ...state, draft: action.text }
    case 'send':
      return { ...state, draft: '', busy: true, error: null, entries: [...state.entries, action.userEntry, action.assistantEntry] }
    case 'streamEvent':
      return applyStreamEvent(state, action.entryId, action.event)
    case 'reply':
      return {
        ...state,
        busy: false,
        entries: patchEntry(state.entries, action.entryId, (e) => ({
          ...e,
          content: action.response.reply,
          notice: action.response.notice,
          traces: action.response.toolCalls,
          pending: action.response.pendingActions,
          images: action.response.images,
          blocks: action.response.blocks,
        })),
      }
    case 'error':
      return { ...state, busy: false, confirming: null, error: action.message }
    case 'confirmStart':
      return { ...state, confirming: action.token, error: null }
    case 'confirmDone':
      return {
        ...state,
        confirming: null,
        entries: patchEntry(state.entries, action.entryId, (entry) => ({
          ...entry,
          images: [...entry.images, ...action.images],
          blocks: [...entry.blocks, ...action.blocks],
          resolved: { ...entry.resolved, [action.token]: { ok: action.ok, told: action.told } },
        })),
      }
    case 'clear':
      return INITIAL_AI_STATE
  }
}
