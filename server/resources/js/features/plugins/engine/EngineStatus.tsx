import { router } from '@inertiajs/react'
import { RefreshCwIcon } from 'lucide-react'
import type { ComponentRuntimeView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Properties, Property } from '@/ui/kit'

export function EngineTrouble({ runtime }: { runtime: ComponentRuntimeView | null }) {
  const t = useT()
  if (runtime === null) return <Callout tone="danger">{t('admin.engine.status.stopped')}</Callout>
  if (runtime.failure === null) return null
  return (
    <Callout tone="danger" title={t('admin.engine.status.refused')}>
      <p>{t('admin.engine.status.refusedHint')}</p>
      <Button variant="outlined" compact icon={RefreshCwIcon} onClick={() => router.reload({ only: ['engine'] })}>
        {t('admin.engine.status.reload')}
      </Button>
    </Callout>
  )
}

export function EngineStatus({ runtime }: { runtime: ComponentRuntimeView | null }) {
  const t = useT()
  if (runtime === null) return null
  const none = t('admin.engine.status.none')

  return (
    <Card title={t('admin.engine.status.title')} description={t('admin.engine.status.body')}>
      <Properties fits>
        <Property label={t('admin.engine.status.active')}>{runtime.active?.generation ?? none}</Property>
        <Property label={t('admin.engine.status.serving')}>{runtime.serving ?? none}</Property>
        <Property label={t('admin.engine.status.calls')}>{runtime.runningCalls}</Property>
        {runtime.droppedAuditRecords > 0 ? <Property label={t('admin.engine.status.dropped')}>{runtime.droppedAuditRecords}</Property> : null}
      </Properties>
      {runtime.failure === null ? null : (
        <p className="text-sm break-words">
          {t('admin.engine.status.reason')}: <code className="font-mono text-xs">{runtime.failure}</code>
        </p>
      )}
    </Card>
  )
}
