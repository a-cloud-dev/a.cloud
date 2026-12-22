import { CALL_LIMITS, nextLayout, type CallLayout, type CallStatus } from '@/ui/CallRoom'

export type CallMessage = { id: string; name: string; text: string; at: number; mine: boolean }

export type CallState = { status: CallStatus; layout: CallLayout; pinned: string | null; chatOpen: boolean; unread: number; messages: CallMessage[] }

export type CallAction =
  | { type: 'status'; status: CallStatus }
  | { type: 'layout' }
  | { type: 'pin'; pinned: string | null }
  | { type: 'chat'; open: boolean }
  | { type: 'message'; message: CallMessage }
  | { type: 'restart' }

export const CALL_START: CallState = { status: 'connecting', layout: 'grid', pinned: null, chatOpen: false, unread: 0, messages: [] }

export function callReducer(state: CallState, action: CallAction): CallState {
  switch (action.type) {
    case 'status':
      return { ...state, status: action.status }
    case 'layout':
      return { ...state, layout: nextLayout(state.layout) }
    case 'pin':
      return { ...state, pinned: action.pinned }
    case 'chat':
      return { ...state, chatOpen: action.open, unread: 0 }
    case 'message':
      return { ...state, unread: state.chatOpen ? 0 : state.unread + 1, messages: [...state.messages, action.message].slice(-CALL_LIMITS.messages) }
    case 'restart':
      return CALL_START
  }
}

const GROUP_MS = 5 * 60 * 1000

export function startsGroup(before: CallMessage | undefined, message: CallMessage): boolean {
  return before === undefined || before.mine !== message.mine || before.name !== message.name || message.at - before.at > GROUP_MS
}
