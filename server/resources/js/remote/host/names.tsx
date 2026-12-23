import { useSyncExternalStore } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { NameField } from '@/ui/NameField'
import type { Session } from './session.ts'

type Props = { session: Session; id: number; props: PropsOf<'NameField'>; events: readonly string[] }

export function RemoteNameField({ session, id, props, events }: Props) {
  const t = useT()
  const visiting = useSyncExternalStore(session.subscribe, () => session.state().visiting)
  return (
    <NameField
      label={props.label}
      initial={props.initial}
      placeholder={props.placeholder}
      problem={props.problem}
      waiting={visiting}
      saveLabel={t('plugin.name.save')}
      cancelLabel={t('plugin.name.cancel')}
      onSave={(name) => {
        if (events.includes('save')) void session.emit(id, 'save', name)
      }}
      onCancel={() => {
        if (events.includes('cancel')) void session.emit(id, 'cancel', null)
      }}
    />
  )
}
