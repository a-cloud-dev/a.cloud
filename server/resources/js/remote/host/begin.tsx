import { Button } from '@/ui/Button'
import { AttachedFiles } from '@/ui/AttachedFiles'
import { useFormat, useT } from '@/i18n'
import { begins } from '@/features/beginning/light'
import { useStore } from '@/store'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { MenuButton } from '@/ui/MenuButton'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { sends, type PartProps } from './part.ts'
import { useBegin, type BeginEntry } from './useBegin.ts'

export const beginMenu = (entries: readonly BeginEntry[]): MenuEntry[] => entries.map(({ id, label, icon, run }) => ({ id, label, icon: icon && PLUGIN_ICON_GLYPHS[icon], onSelect: run }))

function RemoteBegin({ session, node }: PartProps<'Begin'>) {
  const { what, label, with: given, variant = 'outlined', disabled } = node.props
  const t = useT()
  const entries = useBegin(session).entries(String(node.id), { what, with: given })
  const [only] = entries
  if (!only) return null
  if (what !== undefined && label === undefined) return <Button variant={variant} disabled={disabled} className="w-fit" onClick={only.run}>{only.label}</Button>
  return <Menu trigger={<MenuButton disabled={disabled}>{label ?? t('begin.menu')}</MenuButton>} entries={beginMenu(entries)} />
}

function RemoteBegunFiles({ session, node }: PartProps<'BegunFiles'>) {
  const { files, label, disabled = false } = node.props
  const t = useT()
  const format = useFormat()
  useStore(begins)
  const what = session.begun.now()?.message.what
  if (files.length === 0) return null
  const takes = begins.get()?.apps.find(({ id }) => id === session.plugin.id)?.offers.find((offer) => offer.what === what)?.takes ?? {}
  const isCopy = Object.values(takes).includes('copies')
  const says = isCopy ? (files.length > 1 ? 'begin.files.copiedMany' : 'begin.files.copied') : files.length > 1 ? 'begin.files.linkedMany' : 'begin.files.linked'
  const remove = disabled ? undefined : sends(session, node)('remove', (id: string) => id)
  return (
    <div data-slot="begun-files" className="flex min-w-0 flex-col gap-1 self-stretch">
      <AttachedFiles rows label={label ?? t('begin.files')} files={files.map(({ id, name, size, type }) => ({ id, name, type, about: format.bytes(size), entries: [], onRemove: remove && (() => remove(id)) }))} />
      <p className="text-xs text-muted-foreground">{t(says, { name: session.plugin.name })}</p>
    </div>
  )
}

export function BeginPart({ session, node }: PartProps<'Begin' | 'BegunFiles'>) {
  return node.type === 'Begin' ? <RemoteBegin session={session} node={node} /> : <RemoteBegunFiles session={session} node={node} />
}
