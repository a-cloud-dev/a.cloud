import { useState } from 'react'
import { NOTHING_TYPED, send, told, type } from '../toldText'
import { useDebounced } from './useDebounced'
import { useWhenChanged } from './useWhenChanged'

const PAUSE_MS = 250

type Heard = { typed?: (text: string) => void; entered: (text: string) => void }

export function useToldText(value: string, { typed, entered }: Heard) {
  const [state, setState] = useState(NOTHING_TYPED)
  const text = state.text ?? value
  const settled = useDebounced(state.text, PAUSE_MS)
  useWhenChanged(value, () => setState((now) => told(now, value)))
  useWhenChanged(settled, () => {
    if (!typed || settled === null || settled !== state.text || state.sent.at(-1) === settled) return
    setState((now) => send(now, settled))
    typed(settled)
  })
  return {
    text,
    type: (next: string) => setState((now) => type(now, next)),
    enter: (next: string) => {
      setState((now) => send(type(now, next), next))
      entered(next)
    },
  }
}
