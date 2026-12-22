import type { ShareRole } from '@/types/api'
import { useCollectionAccess } from '@/features/share/light'
import { AccessDialog } from '@/ui/AccessDialog'
import { notifyError } from '@/ui/hooks/snackbar'
import { useEnv } from '../state/env'
import { sharesApi } from '../data/shares'
import type { CalendarInfo } from '../engine/model'

const ROLES: readonly ShareRole[] = ['busy', 'view', 'edit', 'manage']

export function CalendarShareDialog({ calendar, onClose }: { calendar: CalendarInfo; onClose: () => void }) {
  const { t, locale } = useEnv()
  const access = useCollectionAccess({
    id: calendar.id,
    api: { ...sharesApi, list: () => sharesApi.list(calendar.id), create: (body) => sharesApi.create(calendar.id, body) },
    roles: ROLES,
    defaultRole: 'view',
    onFailure: () => notifyError(t('cal.share.failed')),
    phaseOf: () => 'ready',
  })
  return (
    <AccessDialog
      title={t('cal.share.title', { name: calendar.name })}
      locale={locale}
      state={access.state}
      roles={ROLES.map((role) => ({ value: role, label: t(`cal.share.role.${role}`), description: t(`cal.share.role.${role}.hint`) }))}
      labels={{ add: t('cal.share.add'), role: t('cal.share.role'), roleOf: t('cal.share.role'), done: t('cal.share.done'), remove: t('cal.share.remove'), noMatches: t('cal.share.noMatches') }}
      entries={access.entries.map((entry) => ({ ...entry, picture: 'person' }))}
      query={access.query}
      matches={[...access.people, ...access.groups]}
      newRole={access.newRole}
      onQuery={access.onQuery}
      onNewRole={access.onNewRole}
      onAdd={access.onAdd}
      onRole={access.onRole}
      onRemove={access.onRemove}
      onClose={onClose}
    />
  )
}
