import { router, usePoll } from '@inertiajs/react'
import { httpApi } from '@/http/client'
import { useRequest } from '@/http/useRequest'
import type { SearchBackfill } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { ProgressBar } from '@/ui/ProgressBar'
import { SettingRow } from '@/ui/SettingRow'

const POLL_MS = 2000

function Watching() {
  usePoll(POLL_MS, { only: ['settings'] })
  return null
}

export function BackfillCard({ backfill }: { backfill: SearchBackfill }) {
  const t = useT()
  const format = useFormat()
  const { busy, error, run } = useRequest()
  const share = backfill.total > 0 ? Math.min(backfill.queued / backfill.total, 1) : 0
  const start = () =>
    run(async () => {
      await httpApi.startSearchBackfill()
      router.reload({ only: ['settings'] })
    })
  const finished = backfill.finishedAt > 0 && !backfill.running
  return (
    <Card title={t('admin.search.backfill.title')} description={t('admin.search.backfill.body')}>
      {backfill.running ? <Watching /> : null}
      {error === null ? null : <Callout tone="warning" title={t('admin.search.backfill.failed')}>{error}</Callout>}
      <SettingRow
        title={backfill.running ? t('admin.search.backfill.running', { source: backfill.source }) : t('admin.search.backfill.idle')}
        description={finished ? t('admin.search.backfill.done', { when: format.dateTime(backfill.finishedAt), count: format.number(backfill.queued) }) : t('admin.search.backfill.hint')}
      >
        <Button onClick={() => void start()} disabled={busy || backfill.running}>
          {t('admin.search.backfill.start')}
        </Button>
      </SettingRow>
      {backfill.running ? (
        <div className="grid gap-1">
          <ProgressBar value={share} label={t('admin.search.backfill.progress')} />
          <p className="text-xs text-muted-foreground">{t('admin.search.backfill.count', { queued: format.number(backfill.queued), total: format.number(backfill.total) })}</p>
        </div>
      ) : null}
    </Card>
  )
}
