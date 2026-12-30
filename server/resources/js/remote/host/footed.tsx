import type { ReactNode } from 'react'
import type { Session } from './session.ts'

type Child = number | string

const isButton = (session: Session, child: Child): boolean => typeof child !== 'string' && session.node(child)?.type === 'Button'

function isAction(session: Session, child: Child): boolean {
  if (typeof child === 'string') return false
  const node = session.node(child)
  if (node?.type === 'Row') return node.props.align === undefined && node.children.length > 0 && node.children.every((inner) => isButton(session, inner))
  return node?.type === 'Button'
}

const footFrom = (session: Session, ids: readonly Child[]): number => ids.findLastIndex((id) => !isAction(session, id)) + 1

const QUIET: ReadonlySet<string> = new Set(['Text', 'Hotkey', 'Dialog', 'CommandPicker', 'FilePicker', 'ReadingRequest', 'Toast', 'Print'])

const HOLDS_FOOT: ReadonlySet<string> = new Set(['Form', 'Stack'])

export function hasOwnFoot(session: Session, ids: readonly Child[]): boolean {
  const last = ids.at(-1)
  if (last === undefined || typeof last === 'string') return false
  const node = session.node(last)
  return isAction(session, last) || (node !== undefined && HOLDS_FOOT.has(node.type) && hasOwnFoot(session, node.children))
}

export function windowFoot(session: Session, ids: readonly Child[]): ReadonlySet<Child> {
  const foot = new Set<Child>()
  let rowed = false
  for (const id of ids.toReversed()) {
    const type = typeof id === 'string' ? undefined : session.node(id)?.type
    if (isAction(session, id) || (type === 'Row' && !rowed)) foot.add(id)
    else if (type === undefined || !QUIET.has(type)) break
    rowed ||= type === 'Row'
  }
  return foot
}

export function footed(session: Session, ids: readonly Child[], drawn: ReactNode[]): ReactNode[] {
  const from = footFrom(session, ids)
  if (from === ids.length) return drawn
  return [
    ...drawn.slice(0, from),
    <div key="actions" data-slot="dialog-actions" className="flex w-full flex-wrap justify-end gap-2">
      {drawn.slice(from)}
    </div>,
  ]
}
