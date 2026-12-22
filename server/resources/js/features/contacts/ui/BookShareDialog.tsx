import type { AddressBookView, ShareRole, ShareTargets } from '@/types/api'
import { useCollectionAccess } from '@/features/share/light'
import { loaders } from '@/http/resources'
import { useLocale } from '@/i18n'
import { AccessDialog } from '@/ui/AccessDialog'
import { notifyError } from '@/ui/hooks/snackbar'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { contactsApi } from '../data/contactsApi'
import { isForbidden } from '../data/errors'
import { useContactsT } from '../messages'

const ROLES = ['view', 'edit', 'manage'] as const satisfies readonly ShareRole[]
const NOBODY: ShareTargets = { people: [], groups: [] }

export function BookShareDialog({ book, onClose }: { book: AddressBookView; onClose: () => void }) {
  const t = useContactsT()
  const locale = useLocale()
  const everyone = useAsyncResult('', loaders.targets(''), NOBODY, 0)
  const access = useCollectionAccess({
    id: book.id,
    api: { list: () => contactsApi.shares(book.id), create: (body) => contactsApi.createShare(book.id, body), update: contactsApi.updateShare, remove: contactsApi.removeShare },
    roles: ROLES,
    defaultRole: 'view',
    onFailure: () => notifyError(t('con.share.failed')),
    phaseOf: (cause) => (isForbidden(cause) ? 'denied' : 'failed'),
  })
  return (
    <AccessDialog
      title={t('con.share.title', { name: book.name })}
      description={t('con.share.who')}
      density="compact"
      locale={locale}
      state={access.state}
      roles={ROLES.map((role) => ({ value: role, label: t(`con.share.role.${role}`), description: t(`con.share.role.${role}.hint`) }))}
      labels={{
        add: t('con.share.add'),
        addGroup: t('con.share.addGroup'),
        role: t('con.share.role'),
        roleOf: t('con.share.role'),
        remove: t('con.share.removeFor'),
        done: t('con.share.done'),
        people: t('con.share.who'),
        owner: t('con.share.owner'),
        empty: t('con.share.empty'),
        loading: t('con.share.loading'),
        denied: t('con.share.denied'),
        failed: t('con.share.loadFailed'),
        retry: t('con.retry'),
      }}
      owner={{ key: 'owner', name: book.owner ?? t('con.share.you'), picture: 'person' }}
      entries={access.entries}
      query={access.query}
      matches={access.people}
      groups={access.offered(everyone)}
      onQuery={access.onQuery}
      onAdd={access.onAdd}
      onRole={access.onRole}
      onRemove={access.onRemove}
      onRetry={access.onRetry}
      onClose={onClose}
    />
  )
}
