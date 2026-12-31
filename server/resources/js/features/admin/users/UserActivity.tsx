import { loadTexts, useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { lazyView } from '@/ui/lazyView'
import { Skeleton } from '@/ui/Skeleton'

function Waiting() {
  const t = useT()
  return (
    <Card title={t('admin.user.activity')} description={t('admin.user.activityLead')}>
      <Skeleton rows={4} />
    </Card>
  )
}

export const UserActivity = lazyView(() => Promise.all([import('./UserActivityCard'), loadTexts(['trail'])]).then(([module]) => module.UserActivityCard), <Waiting />)
