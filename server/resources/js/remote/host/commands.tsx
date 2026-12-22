import { useState } from 'react'
import { KeyboardIcon } from 'lucide-react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { Dialog } from '@/ui/Dialog'
import { Icon } from '@/ui/Icon'
import { CommandPicker } from '@/ui/kit/CommandPicker'
import type { Session } from './session.ts'

type Props = { session: Session; id: number; from: string; props: PropsOf<'CommandPicker'>; events: readonly string[] }

export function RemoteCommandPicker({ session, id, from, props, events }: Props) {
  const t = useT()
  const [dismissed, setDismissed] = useState<number | null>(null)
  if (!props.open || (dismissed !== null && session.sequence() <= dismissed)) return null
  const leave = (name: 'choose' | 'close', detail: string | null) => {
    if (events.includes(name)) session.emit(id, name, detail)
    setDismissed(session.sequence())
  }
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : leave('close', null))} title={props.label} description={from} width={480}>
      <CommandPicker
        options={props.options}
        label={props.label}
        placeholder={props.placeholder ?? props.label}
        emptyText={props.empty ?? t('plugin.command.none')}
        icon={<Icon icon={KeyboardIcon} size={20} />}
        onPick={(chosen) => leave('choose', chosen)}
      />
    </Dialog>
  )
}
