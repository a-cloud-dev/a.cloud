export type Typed = { text: string | null; sent: readonly string[] }

export const NOTHING_TYPED: Typed = { text: null, sent: [] }

export const type = (state: Typed, text: string): Typed => ({ ...state, text })

export const send = (state: Typed, text: string): Typed => ({ ...state, sent: [...state.sent, text] })

export function told(state: Typed, value: string): Typed {
  const at = state.sent.lastIndexOf(value)
  if (at === -1) return NOTHING_TYPED
  const sent = state.sent.slice(at + 1)
  return { text: sent.length === 0 && state.text === value ? null : state.text, sent }
}
