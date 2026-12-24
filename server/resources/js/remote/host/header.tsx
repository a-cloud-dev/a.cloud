import { use, useRef, type ReactNode } from 'react'
import { MoreVerticalIcon } from 'lucide-react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { AppHeader } from '@/ui/AppHeader'
import { Avatar } from '@/ui/Avatar'
import { IconButton } from '@/ui/Button'
import { useFolding } from '@/ui/hooks/useFolding'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { chooseItem, menuEntries } from './actions.tsx'
import { followLink, linkOf } from './linkOf.ts'
import { ColumnWayBack } from './listColumn.tsx'
import { NamedByFrame } from './named.ts'
import type { Session } from './session.ts'
import { useCopy } from './useCopy.ts'

const SQUARE_SIZE = 20

export function From({ name }: { name: string }) {
  const t = useT()
  if (use(NamedByFrame)) return null
  return <span className="hidden text-xs text-subtle sm:inline">{t('plugin.from', { name })}</span>
}

const folds = (node: TreeNode | undefined): node is Extract<TreeNode, { type: 'Button' | 'IconButton' | 'Menu' }> =>
  node?.type === 'IconButton' || node?.type === 'Menu' || (node?.type === 'Button' && node.props.variant !== 'filled')

function useFolded(session: Session) {
  const copy = useCopy(session)
  return (node: TreeNode | undefined): MenuEntry[] => {
    if (!folds(node)) return []
    const id = String(node.id)
    const press = () => void (node.events.includes('press') && session.emit(node.id, 'press', null))
    if (node.type === 'Menu') return [{ kind: 'heading', id, label: node.props.label }, ...menuEntries(node.props, chooseItem(session, node.id, node.events, copy))]
    if (node.type === 'Button') {
      const label = node.children.filter((child) => typeof child === 'string').join('')
      const href = linkOf(session, node.props.to)
      return [{ id, label, danger: node.props.variant === 'danger', disabled: node.props.disabled, onSelect: href === null ? press : () => followLink(session, href) }]
    }
    const { icon, label, pressed, disabled, to } = node.props
    const href = linkOf(session, to)
    const select = () => {
      if (node.props.copy !== undefined) void copy(node.props.copy)
      if (href !== null) followLink(session, href)
      else press()
    }
    return [{ id, label, icon: PLUGIN_ICON_GLYPHS[icon], checked: pressed, disabled, onSelect: select }]
  }
}

type Props = { session: Session; node: Extract<TreeNode, { type: 'AppHeader' }>; children: ReactNode[] }

export function HeaderPart({ session, node, children }: Props) {
  const t = useT()
  const { title, colour } = node.props
  const back = use(ColumnWayBack)
  const row = useRef<HTMLElement>(null)
  const entriesOf = useFolded(session)
  const parts = node.children.map((child, index) => ({ node: typeof child === 'number' ? session.node(child) : undefined, element: children[index] }))
  const foldable = parts.filter((part) => folds(part.node))
  const folded = useFolding(row, foldable.length, `${title}|${JSON.stringify(parts.map((part) => [part.node?.props, part.node?.children]))}`)
  const away = folded === 0 ? [] : foldable.slice(-folded)
  const shown = (from: number, to?: number) => parts.slice(from, to).filter((part) => !away.includes(part)).map((part) => part.element)
  const gap = parts.findIndex((part) => part.node?.type === 'Spacer')
  const from = <From name={session.plugin.name} />
  const more = away.length === 0 ? null : <Menu align="end" trigger={<IconButton small icon={MoreVerticalIcon} label={t('shell.nav.more')} />} entries={away.flatMap((part) => entriesOf(part.node))} />
  const square = colour ? <Avatar name={title} color={colour} square size={SQUARE_SIZE} /> : null
  return (
    <AppHeader
      ref={row}
      title={title}
      sticky
      leading={back || square ? <>{back}{square}</> : undefined}
      wrap={folded > foldable.length}
      actions={gap < 0 ? <>{from}{more}</> : <>{shown(gap + 1)}{more}</>}
    >
      {gap < 0 ? shown(0) : <>{from}{shown(0, gap)}</>}
    </AppHeader>
  )
}
