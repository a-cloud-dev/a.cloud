import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminSecurityOverview } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Item, List } from '@/ui/List'
import { notify } from '@/ui/hooks/snackbar'
import { LogOutIcon, MonitorIcon } from 'lucide-react'

export function SessionsCard({ overview }: { overview: AdminSecurityOverview }) {
  const t = useT()
  const [asking, setAsking] = useState(false)
  const end = () =>
    router.delete('/admin/security/sessions', {
      preserveScroll: true,
      onSuccess: () => {
        setAsking(false)
        notify(t('admin.security.endAllDone'))
      },
    })
  const action = (
    <Button variant="outlined" icon={LogOutIcon} onClick={() => setAsking(true)}>
      {t('admin.security.endAll')}
    </Button>
  )
  return (
    <Card title={t('admin.security.sessionsTitle')} description={t('admin.security.sessionsBody')} actions={action}>
      {asking ? <InlineConfirm title={t('admin.security.endAllTitle')} description={t('admin.security.endAllBody')} confirmLabel={t('admin.security.endAllConfirm')} cancelLabel={t('common.cancel')} onConfirm={end} onCancel={() => setAsking(false)} /> : null}
      <p className="text-sm text-muted-foreground">{t('admin.security.sessionsTotal', { n: overview.totalSessions })}</p>
      {overview.sessionUsers.length > 0 ? (
        <List plain label={t('admin.security.sessionsTop')}>
          {overview.sessionUsers.map((user) => (
            <Item key={user.id} icon={MonitorIcon} title={user.displayName} trailing={<span className="text-sm text-muted-foreground">{t.plural('admin.security.sessionCount', user.sessions)}</span>} />
          ))}
        </List>
      ) : null}
    </Card>
  )
}
