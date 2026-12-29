import { use } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { PageHead } from '@/ui/PageHead'
import { Avatar } from '@/ui/Avatar'
import { cn } from '@/ui/cn'
import { PageHeading } from '@/ui/PageHeading'
import { Filled, NamedByFrame, OwnHeading, TabsBeside } from './named.ts'
import { barredOf } from './pageActions.ts'
import type { PartProps } from './part.ts'

const SQUARE_SIZE = 24
const UNSEEN: ReadonlySet<TreeNode['type']> = new Set(['Spacer', 'Hotkey', 'Toast', 'Dialog', 'CommandPicker', 'FilePicker', 'ReadingRequest'])

export function From({ name }: { name: string }) {
  const t = useT()
  if (use(NamedByFrame)) return null
  return <span className="hidden text-xs text-subtle sm:inline">{t('plugin.from', { name })}</span>
}

export function HeaderPart({ session, node, children = [] }: PartProps<'AppHeader'>) {
  const isFilled = use(Filled)
  const phone = useIsPhone()
  const oneLine = node.props.tabs === 'beside'
  const fill = isFilled && (phone || !oneLine)
  const isOwn = use(OwnHeading)
  const { title, colour } = node.props
  const parts = node.children.map((child, index) => ({ node: typeof child === 'number' ? session.node(child) : undefined, element: children[index] }))
  const { start, end } = barredOf(session, node, { phone, fill: isFilled })
  const barred = new Set<TreeNode>([...start, ...end])
  const left = parts.filter((part) => part.node === undefined || !barred.has(part.node))
  const isSeen = left.some((part) => part.node !== undefined && !UNSEEN.has(part.node.type))
  const hasRow = isSeen || (!fill && !isOwn)
  const isPicture = (part: (typeof left)[number]) => oneLine && part.node?.type === 'Avatar'
  const pictures = left.filter(isPicture).map((part) => part.element)
  const elements = left.filter((part) => !isPicture(part) && (hasRow || part.node?.type !== 'Spacer')).map((part) => part.element)
  if (!fill && !isOwn) {
    const head = (
      <PageHead title={title} oneLine={oneLine} leading={pictures.length > 0 ? <span className="flex shrink-0 items-center -space-x-1">{pictures}</span> : colour ? <Avatar name={title} color={colour} square size={SQUARE_SIZE} /> : undefined}>
        <From name={session.plugin.name} />
        <TabsBeside value={oneLine}>{elements}</TabsBeside>
      </PageHead>
    )
    return isFilled ? <div className="shrink-0 px-4 pt-3 md:px-6">{head}</div> : head
  }
  return (
    <TabsBeside value={oneLine}>
      {isOwn ? null : <PageHeading title={title} />}
      {isSeen ? <div data-slot="page-head" className={cn('@container/head flex shrink-0 flex-wrap items-center gap-2', fill ? 'px-4 pt-3 md:px-6' : 'pb-3', oneLine && '[&>[data-slot=tabs]]:w-full')}>{elements}</div> : elements}
    </TabsBeside>
  )
}
