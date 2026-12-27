import { Suspense, type ReactNode } from 'react'
import { RemoteCalendar, RemoteChart, RemoteGraph, RemoteMonthPicker, RemoteTimeline } from './lazyParts.ts'
import type { PartProps } from './part.ts'

const later = (room: string, part: ReactNode) => <Suspense fallback={<div className={`${room} w-full`} />}>{part}</Suspense>

export function RemoteDrawing({ session, node, children }: PartProps<'Chart' | 'Calendar' | 'Graph' | 'MonthPicker' | 'Timeline'>) {
  switch (node.type) {
    case 'Chart':
      return later('h-60', <RemoteChart session={session} node={node} />)
    case 'Calendar':
      return later('h-96', <RemoteCalendar session={session} node={node}>{children}</RemoteCalendar>)
    case 'Graph':
      return later('h-80', <RemoteGraph session={session} node={node} />)
    case 'MonthPicker':
      return later('h-60', <RemoteMonthPicker session={session} node={node} />)
    case 'Timeline':
      return later('h-60', <RemoteTimeline session={session} node={node} />)
  }
}
