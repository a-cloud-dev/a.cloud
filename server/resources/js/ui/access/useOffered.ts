import { useEffect, useEffectEvent, useState, type KeyboardEvent } from 'react'
import { firstOffered } from '../firstOffered'
import { around, vertical } from '../keys'

type Offered = { query: string; offered: readonly (readonly (string | undefined)[])[]; onPick: (index: number) => void; fieldId: string }

export function useOffered({ query, offered, onPick, fieldId }: Offered) {
  const [state, setState] = useState<{ of: string | null; walked: number | null; closed: boolean }>({ of: null, walked: null, closed: false })
  const { walked, closed } = state.of === query ? state : { walked: null, closed: false }
  const count = offered.length
  const open = count > 0 && !closed
  const active = Math.min(walked ?? firstOffered(query, offered), count - 1)
  const close = useEffectEvent((event: globalThis.KeyboardEvent) => {
    if (event.key !== 'Escape' || event.isComposing || !(event.target instanceof HTMLElement) || event.target.id !== fieldId) return
    event.preventDefault()
    event.stopPropagation()
    setState({ of: query, walked: null, closed: true })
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
      setState({ of: query, walked: !open ? null : active < 0 ? (step > 0 ? 0 : count - 1) : around(active + step, count), closed: false })
    } else if (event.key === 'Enter' && query.trim() !== '') {
      event.preventDefault()
      if (open && active >= 0) onPick(active)
    }
  }
  return { open, closed, active, onKeyDown }
}
