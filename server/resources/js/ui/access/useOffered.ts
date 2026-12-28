import { useEffect, useEffectEvent, useState, type KeyboardEvent } from 'react'
import { around, vertical } from '../keys'

type Offered = { query: string; count: number; onPick: (index: number) => void; fieldId: string }

export function useOffered({ query, count, onPick, fieldId }: Offered) {
  const [state, setState] = useState<{ of: string | null; active: number; closed: boolean }>({ of: null, active: 0, closed: false })
  const { active: held, closed } = state.of === query ? state : { active: 0, closed: false }
  const open = count > 0 && !closed
  const active = Math.min(held, Math.max(0, count - 1))
  const close = useEffectEvent((event: globalThis.KeyboardEvent) => {
    if (event.key !== 'Escape' || event.isComposing || !(event.target instanceof HTMLElement) || event.target.id !== fieldId) return
    event.preventDefault()
    event.stopPropagation()
    setState({ of: query, active: 0, closed: true })
  })
  useEffect(() => {
    if (!open) return
    const press = (event: globalThis.KeyboardEvent) => close(event)
    window.addEventListener('keydown', press, { capture: true })
    return () => window.removeEventListener('keydown', press, { capture: true })
  }, [open])

  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.nativeEvent.isComposing) return
    const step = vertical(event.key)
    if (step !== 0 && count > 0) {
      event.preventDefault()
      setState({ of: query, active: open ? around(active + step, count) : 0, closed: false })
    } else if (event.key === 'Enter' && query.trim() !== '') {
      event.preventDefault()
      if (open) onPick(active)
    }
  }
  return { open, closed, active, onKeyDown }
}
