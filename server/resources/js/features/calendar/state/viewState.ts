import type { Interval } from '@/ui/schedule/machine'
import type { Scope } from '../engine/series'
import type { EventPatch } from '../engine/model'
import type { ViewKind } from './range'
import type { EditorDraft, Guest } from './editorDraft'

export type Anchor = { x: number; y: number }

export type PendingEdit = {
  label: string
  eventId: string
  recurrenceId: string | null
  patch: EventPatch
  copy: boolean
}

export type ViewState = {
  view: ViewKind
  anchorDay: number
  selectedId: string | null
  popover: (Anchor & { occurrenceId: string }) | null
  quick: (Anchor & { interval: Interval; title: string; description?: string; calendarId: string; people: string[]; extraGuests?: Guest[]; side: 'left' | 'right' }) | null
  editor: EditorDraft | null
  scope: PendingEdit | null
  deleting: { eventId: string; recurrenceId: string | null } | null
  findTime: { open: boolean; people: string[]; duration: number; picked: number | null; relax: boolean }
  shortcuts: boolean
  drawer: boolean
  hourHeight: number
  secondZone: string | null
  announcement: string
  dismissedAction: object | null
}

export type ViewAction =
  | { type: 'view'; view: ViewKind }
  | { type: 'goto'; day: number }
  | { type: 'gotoView'; day: number; view: ViewKind }
  | { type: 'select'; id: string | null }
  | { type: 'popover'; value: ViewState['popover'] }
  | { type: 'quick'; value: ViewState['quick'] }
  | { type: 'editor'; value: ViewState['editor'] }
  | { type: 'scope'; value: ViewState['scope'] }
  | { type: 'deleting'; value: ViewState['deleting'] }
  | { type: 'findTime'; value: Partial<ViewState['findTime']> }
  | { type: 'shortcuts'; value: boolean }
  | { type: 'drawer'; value: boolean }
  | { type: 'hourHeight'; value: number }
  | { type: 'secondZone'; value: string | null }
  | { type: 'announce'; value: string }
  | { type: 'dismiss'; value: object | null }
  | { type: 'closeAll' }

export function initialViewState(today: number, view: ViewKind, secondZone: string | null = null): ViewState {
  return {
    view,
    anchorDay: today,
    selectedId: null,
    popover: null,
    quick: null,
    editor: null,
    scope: null,
    deleting: null,
    findTime: { open: false, people: [], duration: 60, picked: null, relax: false },
    shortcuts: false,
    drawer: false,
    hourHeight: 48,
    secondZone,
    announcement: '',
    dismissedAction: null,
  }
}

export function reduceView(state: ViewState, action: ViewAction): ViewState {
  switch (action.type) {
    case 'view':
      return { ...state, view: action.view, popover: null, quick: null }
    case 'goto':
      return { ...state, anchorDay: action.day, popover: null, quick: null }
    case 'gotoView':
      return { ...state, anchorDay: action.day, view: action.view, popover: null, quick: null }
    case 'select':
      return { ...state, selectedId: action.id }
    case 'popover':
      return { ...state, popover: action.value, quick: null }
    case 'quick':
      return { ...state, quick: action.value, popover: null }
    case 'editor':
      return { ...state, editor: action.value, quick: null, popover: null }
    case 'scope':
      return { ...state, scope: action.value }
    case 'deleting':
      return { ...state, deleting: action.value, popover: null }
    case 'findTime':
      return { ...state, findTime: { ...state.findTime, ...action.value } }
    case 'shortcuts':
      return { ...state, shortcuts: action.value }
    case 'drawer':
      return { ...state, drawer: action.value }
    case 'hourHeight':
      return { ...state, hourHeight: Math.min(120, Math.max(24, action.value)) }
    case 'secondZone':
      return { ...state, secondZone: action.value }
    case 'announce':
      return { ...state, announcement: action.value }
    case 'dismiss':
      return { ...state, dismissedAction: action.value }
    case 'closeAll':
      return { ...state, popover: null, quick: null, editor: null, scope: null, deleting: null, shortcuts: false }
  }
}

export type ScopeChoice = Scope
