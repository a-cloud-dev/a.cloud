import { useEffect, useEffectEvent } from 'react'
import { createPortal } from 'react-dom'
import { printPage } from '@/ui/dom/saveText'
import { PaperSchedule } from '@/ui/schedule/PaperSchedule'
import { drawnFrom, entryOf } from './calendarProps.ts'
import { sends, type PartProps } from './part.ts'

function Sheet({ session, id }: { session: PartProps<'Print'>['session']; id: number }) {
  const node = session.node(id)
  if (node?.type !== 'Calendar') return null
  return <PaperSchedule {...drawnFrom(node.props)} date={node.props.date} entries={node.props.entries.map((entry) => entryOf(entry, false))} />
}

export default function RemotePrint({ session, node, children = [] }: PartProps<'Print'>) {
  const close = useEffectEvent(() => sends(session, node)('close')?.())
  useEffect(() => {
    const done = () => close()
    window.addEventListener('afterprint', done, { once: true })
    printPage()
    return () => window.removeEventListener('afterprint', done)
  }, [])
  return createPortal(
    <article data-slot="print" className="hidden bg-background text-foreground print:block">
      <h1 className="m-0 mb-3 text-lg font-semibold">{node.props.title}</h1>
      {node.children.map((child, index) => (typeof child === 'number' && session.node(child)?.type === 'Calendar' ? <Sheet key={child} session={session} id={child} /> : children[index]))}
    </article>,
    document.body,
  )
}
