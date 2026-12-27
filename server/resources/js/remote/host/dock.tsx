import { createContext, use, useState } from 'react'
import { useT } from '@/i18n'
import { cn } from '@/ui/shadcn/utils'
import { DockWindow, type DockSize } from '@/ui/DockWindow'
import { windowFoot } from './footed.tsx'
import { sends, type PartProps } from './part.ts'
import { WindowBody, WindowFoot } from './windowRoom.ts'

export const Away = createContext(false)

function useSize(asked: DockSize | undefined): [DockSize, (size: DockSize) => void] {
  const [picked, pick] = useState<{ over: DockSize | undefined; size: DockSize } | null>(null)
  if (picked !== null && picked.over !== asked) pick(null)
  return [picked !== null && picked.over === asked ? picked.size : (asked ?? 'normal'), (size) => pick({ over: asked, size })]
}

export function RemoteDockWindow({ session, node, children = [] }: PartProps<'DockWindow'>) {
  const on = sends(session, node)
  const t = useT()
  const isAway = use(Away)
  const [size, setSize] = useSize(node.props.size)
  const [tools, setTools] = useState<HTMLElement | null>(null)
  const [rowsAt, setRowsAt] = useState<HTMLElement | null>(null)
  const foot = windowFoot(session, node.children)
  const isRow = (at: number) => {
    const id = node.children[at]
    return typeof id === 'number' && session.node(id)?.type === 'Row'
  }
  const isAtFoot = (at: number) => foot.has(node.children[at])
  const text = node.children.findLast((child) => !foot.has(child) && typeof child !== 'string' && session.node(child)?.type === 'RichText')
  return (
    <DockWindow
      title={node.props.title}
      note={t('plugin.from', { name: session.plugin.name })}
      size={size}
      away={isAway}
      onSize={(next) => {
        setSize(next)
        on('size', () => next)?.()
      }}
      onClose={on('close')}
      takesFocus={session.sequence() > 0}
      footer={
        foot.size > 0 ? (
          <WindowFoot value={{ rowsAt }}>
            <div ref={setTools} className="w-full empty:hidden" />
            {children.map((child, at) => (isAtFoot(at) ? <div key={node.children[at]} className={cn('min-w-0', isRow(at) && 'grow')}>{child}</div> : null))}
          </WindowFoot>
        ) : undefined
      }
    >
      <WindowBody value={{ text: typeof text === 'number' ? text : null, tools: foot.size > 0 ? { at: tools } : undefined }}>
        {children.filter((_, at) => !isAtFoot(at))}
        <div ref={setRowsAt} className="flex flex-col gap-2 empty:hidden" />
      </WindowBody>
    </DockWindow>
  )
}
