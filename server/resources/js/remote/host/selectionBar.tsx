import { ChevronDownIcon } from 'lucide-react'
import { Button, IconButton } from '@/ui/Button'
import { foldedEntries, itemEntries } from '@/ui/fileBar/entries'
import type { BarAction } from '@/ui/fileBar/state'
import { Menu } from '@/ui/Menu'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { SelectionBar, type ChosenAction } from '@/ui/SelectionBar'
import { isBarred, useTold } from './pageActions.ts'
import { sends, useTree, type PartProps } from './part.ts'

type Told = NonNullable<ReturnType<ReturnType<typeof useTold>>>

function Shown({ action, values, press }: { action: BarAction; values: Map<string, Told['values'][number][1]>; press: (id: string) => void }) {
  const { disabled, pressed, count } = values.get(action.id) ?? {}
  const own = action.items ? {} : { onClick: () => press(action.id), 'aria-pressed': pressed }
  const face = action.icon ? (
    <IconButton small icon={PLUGIN_ICON_GLYPHS[action.icon]} label={action.label} count={count} filled={pressed} disabled={disabled} {...own} />
  ) : (
    <Button compact variant={action.variant === 'filled' ? 'filled' : 'text'} tone={action.variant === 'danger' ? 'danger' : 'default'} endIcon={action.items ? ChevronDownIcon : undefined} disabled={disabled} {...own}>
      {action.label}
    </Button>
  )
  return action.items ? <Menu trigger={face} entries={itemEntries(action.items, values, press)} /> : face
}

export function RemoteSelectionBar({ session, node, children = [] }: PartProps<'SelectionBar'>) {
  useTree(session)
  const tell = useTold(session)
  const on = sends(session, node)
  const all = node.children.map((child, index) => {
    const own = typeof child === 'number' ? session.node(child) : undefined
    return { id: String(child), element: children[index], type: own?.type, told: own && isBarred(own) ? tell(own) : undefined }
  })
  const edge = node.props.rests === 'here' ? all.findIndex(({ type }) => type === 'Spacer') : -1
  const parts = edge < 0 ? all : all.slice(0, edge)
  const resting = edge < 0 ? undefined : all.slice(edge + 1).map(({ element }) => element)
  const told = parts.flatMap((part) => part.told ?? [])
  const values = new Map(told.flatMap((one) => one.values))
  const run = new Map(told.flatMap((one) => [...one.run]))
  const press = (id: string) => run.get(id)?.()
  const isRest = ({ items, icon }: BarAction) => items !== undefined && icon === 'more'
  const actions = parts.flatMap<ChosenAction>(({ id, element, told: one }) => {
    if (!one) return { id, shown: element, stays: true }
    if (isRest(one.action)) return []
    return { id, shown: <Shown action={one.action} values={values} press={press} />, entry: foldedEntries([one.action], values, press)[0] }
  })
  const rest = told.flatMap(({ action }) => (isRest(action) ? itemEntries(action.items ?? [], values, press) : []))
  return <SelectionBar count={node.props.count} total={node.props.total} actions={actions} rest={rest} onAll={on('all')} onClear={on('clear')} resting={resting} over={node.props.rests === 'title'} />
}
