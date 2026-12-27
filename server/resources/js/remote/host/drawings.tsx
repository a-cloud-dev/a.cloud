import { RemoteCalendar, RemoteChart, RemoteGraph, RemoteMonthPicker, RemoteTimeline } from './lazyParts.tsx'
import type { PartProps } from './part.ts'

export function RemoteDrawing({ session, node, children }: PartProps<'Chart' | 'Calendar' | 'Graph' | 'MonthPicker' | 'Timeline'>) {
  switch (node.type) {
    case 'Chart':
      return <RemoteChart session={session} node={node} />
    case 'Calendar':
      return <RemoteCalendar session={session} node={node}>{children}</RemoteCalendar>
    case 'Graph':
      return <RemoteGraph session={session} node={node} />
    case 'MonthPicker':
      return <RemoteMonthPicker session={session} node={node} />
    case 'Timeline':
      return <RemoteTimeline session={session} node={node} />
  }
}
