import { useState } from 'react'
import { KeyboardIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { CommandPalette } from '@/ui/CommandPalette'
import type { PartProps } from './part.ts'

export function RemoteCommandPicker({ session, node }: PartProps<'CommandPicker'>) {
  const { id, props, events } = node
  const t = useT()
  const [dismissed, setDismissed] = useState<number | null>(null)
  const [query, setQuery] = useState('')
  if (!props.open || (dismissed !== null && session.sequence() <= dismissed)) return null
  const leave = (name: 'choose' | 'close', detail: string | null) => {
    if (events.includes(name)) session.emit(id, name, detail)
    setDismissed(session.sequence())
    setQuery('')
  }
  const wanted = query.trim().toLowerCase()
  const found = props.options.filter((option) => option.label.toLowerCase().includes(wanted))
  return (
    <CommandPalette
      open
      onOpenChange={(open) => (open ? undefined : leave('close', null))}
      title={props.label}
      placeholder={props.placeholder ?? props.label}
      empty={props.empty ?? t('plugin.command.none')}
      query={query}
      onQueryChange={setQuery}
      closeOnPick={false}
      groups={[{ id: 'commands', heading: t('plugin.from', { name: session.plugin.name }), items: found.map((option) => ({ id: option.id, label: option.label, icon: KeyboardIcon, onSelect: () => leave('choose', option.id) })) }]}
    />
  )
}
