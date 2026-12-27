import { router } from '@inertiajs/react'
import type { HealthCheckView, SearchGivenUp } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'
import { StatusChip } from '@/ui/kit'
import { Card } from '@/ui/Card'
import { Toolbar } from '@/ui/Toolbar'
import { useListKeys } from '@/ui/hooks/useListKeys'
import { GivenUp } from './GivenUp'
import { SIGNALS, knownId, messageOf, needsAttention, paramsOf } from './model'
import { RefreshCwIcon } from 'lucide-react'

function Row({ check, givenUp }: { check: HealthCheckView; givenUp: SearchGivenUp[] }) {
  const t = useT()
  const format = useFormat()
  const id = knownId(check.id)
  if (!id) return null
  const params = paramsOf(check, { bytes: format.bytes }, t)
  const part = check.status === 'ok' ? 'ok' : check.status
  return (
    <li data-row className="grid gap-1 border-b border-border px-4 py-3 last:border-b-0">
      <div className="flex min-h-control items-center gap-3">
        <h2 className="min-w-0 flex-1 truncate text-base font-medium">{t(messageOf(id, 'title'))}</h2>
        <StatusChip label={t(`admin.health.status.${check.status}`)} signal={SIGNALS[check.status]} />
      </div>
      <p className="text-sm text-muted-foreground">{t(messageOf(id, part), params)}</p>
      {needsAttention(check.status) ? (
        <p className="text-sm">
          <span className="font-medium">{t('admin.health.fix')}: </span>
          <span className="text-muted-foreground">{t(messageOf(id, 'fix'))}</span>
        </p>
      ) : null}
      {id === 'search' ? <GivenUp jobs={givenUp} /> : null}
    </li>
  )
}

export function HealthView({ checks, givenUp = [] }: { checks: HealthCheckView[]; givenUp?: SearchGivenUp[] }) {
  const t = useT()
  useListKeys()
  const attention = checks.filter((check) => needsAttention(check.status)).length
  const recheck = (
    <Button icon={RefreshCwIcon} onClick={() => router.reload({ only: ['checks', 'givenUp'] })}>
      {t('admin.health.recheck')}
    </Button>
  )
  return (
    <Page title={t('admin.health.title')} tab={t('admin.nav.health')} lead={t('admin.health.lead')}>
      <Toolbar label={t('admin.health.title')} end={recheck}>
        <span className="text-sm text-muted-foreground">{attention === 0 ? t('admin.health.allOk') : t.plural('admin.health.attention', attention)}</span>
      </Toolbar>
      {checks.length === 0 ? (
        <Empty layout="note" title={t('admin.health.empty')} />
      ) : (
        <Card flush>
          <ul aria-label={t('admin.health.title')} className="m-0 list-none p-0">
            {checks.map((check) => (
              <Row key={check.id} check={check} givenUp={givenUp} />
            ))}
          </ul>
        </Card>
      )}
    </Page>
  )
}
