import { Dot } from './kit/Dot'
import type { Signal } from './theme/signal'

export function MenuDot({ signal, label }: { signal: Signal; label?: string }) {
  return (
    <span data-slot="menu-dot" role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : 'true'} className="grid size-4 place-items-center">
      <Dot signal={signal} />
    </span>
  )
}
