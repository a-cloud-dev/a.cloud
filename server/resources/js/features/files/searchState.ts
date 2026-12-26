type SearchState = { typed: string | null; open: boolean; active: number }

export const initialSearch: SearchState = { typed: null, open: false, active: -1 }

type SearchEvent =
  | { type: 'type'; value: string }
  | { type: 'open' }
  | { type: 'close' }
  | { type: 'step'; delta: 1 | -1; count: number }

export function searchReducer(state: SearchState, event: SearchEvent): SearchState {
  switch (event.type) {
    case 'type':
      return { ...state, typed: event.value, open: true, active: -1 }
    case 'open':
      return state.open ? state : { ...state, open: true }
    case 'close':
      return state.open ? { ...state, open: false, active: -1 } : state
    case 'step': {
      if (event.count === 0) return state
      const slots = event.count + 1
      const next = ((state.active + 1 + event.delta + slots) % slots) - 1
      return { ...state, active: next }
    }
  }
}
