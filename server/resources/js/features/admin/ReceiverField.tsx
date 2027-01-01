import type { AdminUser, DeletionMode, TeamFolderView } from '@/types/api'
import { useT } from '@/i18n'
import { SelectField } from '@/ui/Fields'
import { nameAmong } from './users/nameAmong'

type Props = { mode: DeletionMode; leaver: number; users: AdminUser[]; teams: TeamFolderView[]; value: number | null; onChange: (target: number) => void }

export function ReceiverField({ mode, leaver, users, teams, value, onChange }: Props) {
  const t = useT()
  if (mode === 'keep') return null
  const people = users.filter((other) => other.id !== leaver && !other.isDisabled).map((other) => ({ id: other.id, label: nameAmong(users, other) }))
  const folders = teams.filter((team) => team.deletedAt === null).map((team) => ({ id: team.id, label: team.name }))
  return (
    <SelectField label={t('admin.users.fate.target')} value={value ?? ''} onChange={(event) => onChange(Number(event.target.value))}>
      {value === null ? (
        <option value="" disabled>
          —
        </option>
      ) : null}
      {(mode === 'user' ? people : folders).map((option) => (
        <option key={option.id} value={option.id}>
          {option.label}
        </option>
      ))}
    </SelectField>
  )
}
