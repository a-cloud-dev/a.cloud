import { useSyncExternalStore } from 'react'
import type { NavTab, NavTold } from '@/ui/hooks/appBar'
import { linkOf } from './linkOf.ts'
import type { Session } from './session.ts'

const NAVIGATING = ['NavSection', 'NavItem', 'NavAction']

function told(session: Session, page: number): NavTold {
  const node = session.node(page)
  if (node?.type !== 'Page') return { mode: 'side', tabs: [] }
  const nodes = (ids: readonly (number | string)[]) => ids.flatMap((id) => (typeof id === 'string' ? [] : (session.node(id) ?? [])))
  const parts = nodes(node.children)
  const tabs = parts.filter((part) => part.type === 'NavSection').flatMap((section) => nodes(section.children)).flatMap((item): NavTab[] => {
    if (item.type !== 'NavItem') return []
    const { label, to, icon, colour, active, pressed, count, strong } = item.props
    const href = linkOf(session, to) ?? undefined
    const press = item.events.includes('press') ? item.id : undefined
    return href === undefined && press === undefined ? [] : [{ href, press, pressed, label, icon: icon ?? 'list', colour, active: active ?? false, count, strong }]
  })
  const bare = node.props.fill === true && !parts.some((part) => NAVIGATING.includes(part.type))
  return { mode: node.props.nav ?? (bare ? 'bare' : 'side'), tabs }
}

export function useNavTold(session: Session, page: number): string {
  return useSyncExternalStore(session.subscribe, () => JSON.stringify(told(session, page)))
}
