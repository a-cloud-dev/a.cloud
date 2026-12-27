import { sends, type NodeOf } from './part.ts'
import type { Session } from './session.ts'

export function pressOf(session: Session, node: NodeOf<'ListItem'>): (() => void) | undefined {
  const { pick, title } = node.props
  if (!pick) return sends(session, node)('press')
  if (!node.events.includes('pick')) return undefined
  return () => session.picks.ask({ ...pick, node: node.id, label: title, tell: (files) => session.emit(node.id, 'pick', files) })
}
