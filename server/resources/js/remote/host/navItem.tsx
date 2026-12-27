import { EllipsisVerticalIcon } from 'lucide-react'
import { Avatar } from '@/ui/Avatar'
import { IconButton } from '@/ui/Button'
import { useT } from '@/i18n'
import { Dot } from '@/ui/kit/Dot'
import { Menu } from '@/ui/Menu'
import { NavItem } from '@/ui/NavItem'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { TickItem } from '@/ui/SideList'
import { ProblemSign } from '@/ui/ProblemSign'
import { chooseItem, menuEntries } from './actions.tsx'
import { useSent } from './draft.ts'
import { linkOf } from './linkOf.ts'
import { sends, type PartProps } from './part.ts'
import { useCopy } from './useCopy.ts'

const SQUARE_SIZE = 16

export function NavItemPart({ session, node }: PartProps<'NavItem'>) {
  const { label, to, icon, colour, active, pressed, signal, count } = node.props
  const t = useT()
  const copy = useCopy(session)
  const href = linkOf(session, to) ?? undefined
  const press = sends(session, node)('press')
  const [isOn, setOn] = useSent(session, pressed ?? false, () => session.emit(node.id, 'press', null), 'choice')
  if (href === undefined && !press) return null
  const items = node.props.menu ?? []
  const more = items.length > 0 ? <Menu align="end" trigger={<IconButton small icon={EllipsisVerticalIcon} label={t('plugin.nav.more', { name: label })} />} entries={menuEntries({ items }, chooseItem(session, node.id, node.events, copy))} /> : undefined
  const { problem } = node.props
  const sign = problem ? <ProblemSign name={label} text={problem.text} action={problem.action} onAction={sends(session, node)('problem')} /> : undefined
  if (signal && href === undefined) return <TickItem label={label} icon={<Dot signal={signal} />} count={count} check={{ checked: isOn, onChange: setOn }} trailing={more} sign={sign} />
  const leading = colour ? <Avatar name={label} color={colour} square size={SQUARE_SIZE} /> : signal ? <Dot signal={signal} /> : PLUGIN_ICON_GLYPHS[icon ?? 'list']
  return <NavItem href={href} onPress={press} pressed={pressed} label={label} icon={leading} active={active ?? false} count={count} strong={node.props.strong} trailing={more} sign={sign} prefetch={false} />
}
