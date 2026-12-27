import { use } from 'react'
import { InStrip } from '@/ui/navStrip'
import { RemoteCalendar, RemoteChart, RemoteGraph, RemoteMonthPicker, RemoteTimeline } from './lazyParts.tsx'
import type { PartProps } from './part.ts'

function SmallMonth(props: PartProps<'MonthPicker'>) {
  return use(InStrip) ? null : <RemoteMonthPicker {...props} />
}

export function RemoteDrawing({ session, node, children }: PartProps<'Chart' | 'Calendar' | 'Graph' | 'MonthPicker' | 'Timeline'>) {
  switch (node.type) {
    case 'Chart':
      return <RemoteChart session={session} node={node} />
    case 'Calendar':
      return <RemoteCalendar session={session} node={node}>{children}</RemoteCalendar>
    case 'Graph':
      return <RemoteGraph session={session} node={node} />
    case 'MonthPicker':
      return <SmallMonth session={session} node={node} />
    case 'Timeline':
      return <RemoteTimeline session={session} node={node} />
  }
}
