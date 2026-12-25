import { use, type ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { PageHead } from '@/ui/PageHead'
import { Avatar } from '@/ui/Avatar'
import { cn } from '@/ui/cn'
import { PageHeading } from '@/ui/PageHeading'
import { Filled, NamedByFrame, OwnHeading } from './named.ts'
import { barredOf } from './pageActions.ts'
import type { Session } from './session.ts'

const SQUARE_SIZE = 24
const UNSEEN: ReadonlySet<TreeNode['type']> = new Set(['Spacer', 'Hotkey', 'Toast', 'Dialog', 'CommandPicker', 'FilePicker'])

export function From({ name }: { name: string }) {
  const t = useT()
  if (use(NamedByFrame)) return null
  return <span className="hidden text-xs text-subtle sm:inline">{t('plugin.from', { name })}</span>
}

type Props = { session: Session; node: Extract<TreeNode, { type: 'AppHeader' }>; children: ReactNode[] }

export function HeaderPart({ session, node, children }: Props) {
  const fill = use(Filled)
  const isOwn = use(OwnHeading)
  const { title, colour } = node.props
  const parts = node.children.map((child, index) => ({ node: typeof child === 'number' ? session.node(child) : undefined, element: children[index] }))
  const { start, end } = barredOf(session, node, { phone: useIsPhone(), fill })
  const barred = new Set<TreeNode>([...start, ...end])
  const left = parts.filter((part) => part.node === undefined || !barred.has(part.node))
  const isSeen = left.some((part) => part.node !== undefined && !UNSEEN.has(part.node.type))
  const hasRow = isSeen || (!fill && !isOwn)
  const elements = left.filter((part) => hasRow || part.node?.type !== 'Spacer').map((part) => part.element)
  if (!fill && !isOwn)
    return (
      <PageHead title={title} leading={colour ? <Avatar name={title} color={colour} square size={SQUARE_SIZE} /> : undefined}>
        <From name={session.plugin.name} />
        {elements}
      </PageHead>
    )
  return (
    <>
      {isOwn ? null : <PageHeading title={title} />}
      {isSeen ? <div data-slot="page-head" className={cn('flex shrink-0 flex-wrap items-center gap-2', fill ? 'px-4 pt-3 md:px-6' : 'pb-3')}>{elements}</div> : elements}
    </>
  )
}
