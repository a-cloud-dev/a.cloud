import type { MouseEvent } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { Menu } from '@/ui/Menu'
import { menuEntries } from './actions.tsx'

export type MenuAsked = { key: string; x: number; y: number }

export const keyIn = (target: EventTarget | null) => (target instanceof Element ? target.closest('[data-occ]')?.getAttribute('data-occ') : null)

export function entryAt({ target, clientX: x, clientY: y }: MouseEvent): MenuAsked | null {
  const key = keyIn(target) ?? keyIn(document.elementFromPoint(x, y))
  return key ? { key, x, y } : null
}

type Props = { asked: MenuAsked; items: NonNullable<PropsOf<'Calendar'>['menu']>; onChoose: (item: string) => void; onClose: () => void }

export function CalendarMenu({ asked, items, onChoose, onClose }: Props) {
  const at = <span aria-hidden="true" className="pointer-events-none fixed size-0" style={{ left: asked.x, top: asked.y }} />
  return <Menu open trigger={at} entries={menuEntries({ items }, (item) => onChoose(item.id))} restoreFocus={false} onOpenChange={(isOpen) => (isOpen ? undefined : onClose())} />
}
