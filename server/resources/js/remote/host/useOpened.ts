import { useState } from 'react'

type Opened = { asked?: string; shown: string | null; stepped: readonly string[] }

const taken = (state: Opened, asked: string | undefined): Opened =>
  asked !== undefined && state.stepped.includes(asked) ? { ...state, asked } : { asked, shown: asked ?? null, stepped: [] }

export function useOpened(asked: string | undefined, told?: (id: string) => void, closed?: () => void) {
  const [state, setState] = useState<Opened>({ shown: null, stepped: [] })
  const now = state.asked === asked ? state : taken(state, asked)
  if (now !== state) setState(now)
  return {
    shown: now.shown,
    show: (id: string) => {
      setState({ ...now, shown: id, stepped: [...now.stepped, id] })
      told?.(id)
    },
    close: () => {
      setState({ ...now, shown: null, stepped: asked === undefined ? [] : now.stepped })
      closed?.()
    },
  }
}
