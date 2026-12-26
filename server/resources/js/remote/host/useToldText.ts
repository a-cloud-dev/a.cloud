import { useEffect, useEffectEvent, useState } from 'react'
import { later } from '@/ui/timers'
import { NOTHING_TYPED, send, told, type } from './toldText'

const PAUSE_MS = 250

type Heard = { typed?: (text: string) => void; entered: (text: string) => void }

export function useToldText(value: string, { typed, entered }: Heard) {
  const [state, setState] = useState(NOTHING_TYPED)
  const [answer, setAnswer] = useState<string | null>(null)
  if (answer !== value) {
    setAnswer(value)
    setState(told(state, value))
  }
  const paused = useEffectEvent((text: string) => {
    if (!typed || state.sent.at(-1) === text) return
    setState((now) => send(now, text))
    typed(text)
  })
  const own = state.text
  useEffect(() => (own === null ? undefined : later(() => paused(own), PAUSE_MS)), [own])
  return {
    text: own ?? value,
    type: (next: string) => setState((now) => type(now, next)),
    enter: (next: string) => {
      setState((now) => send(type(now, next), next))
      entered(next)
    },
  }
}
