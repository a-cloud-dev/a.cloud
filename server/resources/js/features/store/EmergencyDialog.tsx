import type { WithdrawnThing } from '@/types/api'
import { useT } from '@/i18n'
import { TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'

type Props = { id: string; title: string; thing: WithdrawnThing; submit: string; onClose: () => void }

export const managedPath = (id: string, what: 'emergency' | 'management'): string => `/admin/apps/${encodeURIComponent(id)}/${what}`

export function EmergencyDialog({ id, title, thing, submit, onClose }: Props) {
  const t = useT()
  return (
    <FormDialog title={title} description={t('store.managed.stopBody')} action={managedPath(id, 'emergency')} method="post" transform={({ reason }) => ({ reason, withdraw: thing })} submit={submit} onClose={onClose}>
      {(error) => <TextField name="reason" label={t('store.managed.why')} error={error('reason')} maxLength={300} required autoFocus autoComplete="off" />}
    </FormDialog>
  )
}
