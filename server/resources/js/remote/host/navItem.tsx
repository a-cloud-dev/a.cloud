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
import { useChoices } from './actions.tsx'
import { useSent } from './draft.ts'
import { linkOf } from './linkOf.ts'
import { sends, type PartProps } from './part.ts'

const SQUARE_SIZE = 16

export function NavItemPart({ session, node }: PartProps<'NavItem'>) {
  const { label, to, icon, colour, active, pressed, signal, count } = node.props
  const t = useT()
  const choices = useChoices(session, node, node.props.menu)
  const href = linkOf(session, to) ?? undefined
  const press = sends(session, node)('press')
  const [isOn, setOn] = useSent(session, pressed ?? false, () => session.emit(node.id, 'press', null), 'choice')
  if (href === undefined && !press) return null
  const more = choices.length > 0 ? <Menu align="end" trigger={<IconButton small icon={EllipsisVerticalIcon} label={t('plugin.nav.more', { name: label })} />} entries={choices} /> : undefined
  const { problem } = node.props
  const sign = problem ? <ProblemSign name={label} text={problem.text} action={problem.action} onAction={sends(session, node)('problem')} /> : undefined
  if (signal && href === undefined) return <TickItem label={label} signal={signal} count={count} check={{ checked: isOn, onChange: setOn }} trailing={more} sign={sign} />
  const leading = colour ? <Avatar name={label} color={colour} square size={SQUARE_SIZE} /> : signal ? <Dot signal={signal} /> : PLUGIN_ICON_GLYPHS[icon ?? 'list']
  return <NavItem href={href} onPress={press} pressed={pressed} stays={node.props.stays} label={label} icon={leading} active={active ?? false} count={count} strong={node.props.strong} trailing={more} sign={sign} prefetch={false} />
}
