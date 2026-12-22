export type InputState = { source: string; text: string; caret: number; active: number; dismissed: boolean; busy: boolean; failed: boolean }

export type InputAction =
  | { type: 'load'; text: string }
  | { type: 'edit'; text: string; caret: number }
  | { type: 'caret'; caret: number }
  | { type: 'move'; active: number }
  | { type: 'dismiss' }
  | { type: 'send' }
  | { type: 'sent'; text: string }
  | { type: 'failed' }

export function inputWith(text: string): InputState {
  return { source: text, text, caret: text.length, active: 0, dismissed: false, busy: false, failed: false }
}

export function inputReducer(state: InputState, action: InputAction): InputState {
  switch (action.type) {
    case 'load':
      return { ...inputWith(action.text), busy: state.busy }
    case 'edit':
      return { ...state, text: action.text, caret: action.caret, active: 0, dismissed: false, failed: false }
    case 'caret':
      return { ...state, caret: action.caret }
    case 'move':
      return { ...state, active: action.active }
    case 'dismiss':
      return { ...state, dismissed: true }
    case 'send':
      return { ...state, busy: true, failed: false }
    case 'sent': {
      const text = state.text.startsWith(action.text) ? state.text.slice(action.text.length) : state.text
      return { ...inputWith(text), source: state.source }
    }
    case 'failed':
      return { ...state, busy: false, failed: true }
  }
}
