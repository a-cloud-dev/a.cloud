import { useSyncExternalStore } from 'react'
import { NameField } from '@/ui/NameField'
import { sends, type PartProps } from './part.ts'

export function RemoteNameField({ session, node }: PartProps<'NameField'>) {
  const { props } = node
  const on = sends(session, node)
  const visiting = useSyncExternalStore(session.subscribe, () => session.state().visiting)
  return (
    <NameField
      label={props.label}
      initial={props.initial}
      placeholder={props.placeholder}
      problem={props.problem}
      waiting={visiting}
      onSave={(name) => on('save', () => name)?.()}
      onCancel={() => on('cancel')?.()}
    />
  )
}
