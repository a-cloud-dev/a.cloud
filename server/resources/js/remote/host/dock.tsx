import { use, useState, type ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { DockWindow, type DockSize } from '@/ui/DockWindow'
import { footFrom } from './footed.tsx'
import { OpenedWith } from './shell.tsx'
import type { Session } from './session.ts'

type Props = { session: Session; node: Extract<TreeNode, { type: 'DockWindow' }>; children: ReactNode[] }

function useSize(asked: DockSize | undefined): [DockSize, (size: DockSize) => void] {
  const [picked, pick] = useState<{ over: DockSize | undefined; size: DockSize } | null>(null)
  if (picked !== null && picked.over !== asked) pick(null)
  return [picked !== null && picked.over === asked ? picked.size : (asked ?? 'normal'), (size) => pick({ over: asked, size })]
}

export function RemoteDockWindow({ session, node, children }: Props) {
  const t = useT()
  const [size, setSize] = useSize(node.props.size)
  const openedWith = use(OpenedWith)
  const from = footFrom(session, node.children)
  const listens = (name: string) => node.events.includes(name)
  return (
    <DockWindow
      title={node.props.title}
      note={t('plugin.from', { name: session.plugin.name })}
      size={size}
      onSize={(next) => {
        setSize(next)
        if (listens('size')) void session.emit(node.id, 'size', next)
      }}
      onClose={listens('close') ? () => void session.emit(node.id, 'close', null) : undefined}
      takesFocus={!openedWith.includes(node.id)}
      footer={from < children.length ? children.slice(from) : undefined}
      texts={{ small: t('plugin.dock.small'), restore: t('plugin.dock.restore'), large: t('plugin.dock.large'), smaller: t('plugin.dock.smaller'), close: t('common.close') }}
    >
      {children.slice(0, from)}
    </DockWindow>
  )
}
