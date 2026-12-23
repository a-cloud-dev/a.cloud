import { Suspense, use, type ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { RemoteCalendar, RemoteChart, RemoteGraph, RemoteTimeline } from './lazyParts.ts'
import { Filled } from './named.ts'
import type { Session } from './session.ts'

type Props = { session: Session; id: number; node: Extract<TreeNode, { type: 'Chart' | 'Calendar' | 'Graph' | 'Timeline' }>; children: ReactNode }

const room = (className: string) => <div className={className} />

export function RemoteDrawing({ session, id, node, children }: Props) {
  const filled = use(Filled)
  const listens = (name: string) => node.events.includes(name)
  switch (node.type) {
    case 'Chart':
      return (
        <Suspense fallback={room('h-60 w-full')}>
          <RemoteChart props={node.props} onPress={listens('press') ? (chosen) => void session.emit(id, 'press', chosen) : undefined} />
        </Suspense>
      )
    case 'Calendar':
      return (
        <Suspense fallback={room('h-96 w-full')}>
          <RemoteCalendar session={session} id={id} props={node.props} events={node.events} filled={filled} card={node.children.length > 0 ? children : null} />
        </Suspense>
      )
    case 'Graph':
      return (
        <Suspense fallback={room('h-80 w-full')}>
          <RemoteGraph session={session} id={id} props={node.props} events={node.events} />
        </Suspense>
      )
    case 'Timeline':
      return (
        <Suspense fallback={room('h-60 w-full')}>
          <RemoteTimeline session={session} id={id} props={node.props} events={node.events} />
        </Suspense>
      )
  }
}
