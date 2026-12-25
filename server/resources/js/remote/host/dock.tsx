import { createContext, use, useState } from 'react'
import { useT } from '@/i18n'
import { DockWindow, type DockSize } from '@/ui/DockWindow'
import { footFrom } from './footed.tsx'
import { sends, type PartProps } from './part.ts'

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
  const from = footFrom(session, node.children)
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
      footer={from < children.length ? children.slice(from) : undefined}
      texts={{ small: t('plugin.dock.small'), restore: t('plugin.dock.restore'), large: t('plugin.dock.large'), smaller: t('plugin.dock.smaller'), close: t('common.close') }}
    >
      {children.slice(0, from)}
    </DockWindow>
  )
}
