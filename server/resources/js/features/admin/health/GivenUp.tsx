import { router } from '@inertiajs/react'
import { useState } from 'react'
import type { SearchGivenUp } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { RotateCcwIcon } from 'lucide-react'

export function GivenUp({ jobs }: { jobs: SearchGivenUp[] }) {
  const t = useT()
  const [busy, setBusy] = useState(false)
  if (jobs.length === 0) return null
  const retry = () =>
    router.post('/admin/search/retry', {}, { preserveScroll: true, onStart: () => setBusy(true), onFinish: () => setBusy(false) })
  return (
    <div className="grid justify-items-start gap-2">
      <ul className="m-0 list-none p-0 text-sm text-muted-foreground">
        {jobs.map((job) => (
          <li key={job.reason}>{t.plural('admin.health.search.givenUp', job.count, { reason: job.reason || t('admin.health.search.brokeOff') })}</li>
        ))}
      </ul>
      <Button icon={RotateCcwIcon} disabled={busy} onClick={retry}>
        {t('admin.health.search.retry')}
      </Button>
    </div>
  )
}
