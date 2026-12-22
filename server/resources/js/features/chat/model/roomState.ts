import type { ChatCallJoin, ChatMessage } from '@/types/api'
import type { Target } from './target'

export type PanelId = 'details' | 'settings' | 'closed'

export type RoomState = { target: Target | null; call: { join: ChatCallJoin; video: boolean } | null; panel: PanelId; search: string | null; saving: ChatMessage | null; reveal: { key: string; turn: number } | null }

export type RoomAction = { type: 'target'; target: Target | null } | { type: 'call'; call: RoomState['call'] } | { type: 'panel'; panel?: PanelId } | { type: 'search'; term: string | null } | { type: 'saving'; message: ChatMessage | null } | { type: 'reveal'; key: string }

export const ROOM_START: RoomState = { target: null, call: null, panel: 'details', search: null, saving: null, reveal: null }

export const NARROW_START: RoomState = { ...ROOM_START, panel: 'closed' }

export function roomReducer(state: RoomState, action: RoomAction): RoomState {
  switch (action.type) {
    case 'target':
      return { ...state, target: action.target }
    case 'call':
      return { ...state, call: action.call, reveal: null }
    case 'reveal':
      return { ...state, reveal: { key: action.key, turn: (state.reveal?.turn ?? 0) + 1 } }
    case 'saving':
      return { ...state, saving: action.message }
    case 'search':
      return { ...state, search: action.term }
    case 'panel':
      return { ...state, panel: action.panel ?? (state.panel === 'closed' ? 'details' : 'closed') }
  }
}
