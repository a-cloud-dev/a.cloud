import { router } from '@inertiajs/react'
import { RefreshCwIcon } from 'lucide-react'
import type { ComponentRuntimeView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Properties, Property } from '@/ui/kit'

export function EngineStatus({ runtime }: { runtime: ComponentRuntimeView | null }) {
  const t = useT()
  if (runtime === null) return <Callout tone="danger">{t('admin.engine.status.stopped')}</Callout>
  const none = t('admin.engine.status.none')

  return (
    <Card title={t('admin.engine.status.title')} description={t('admin.engine.status.body')}>
      {runtime.failure === null ? null : (
        <Callout tone="danger" title={t('admin.engine.status.refused')}>
          <p className="break-words font-mono text-xs">{runtime.failure}</p>
          <p>{t('admin.engine.status.refusedHint')}</p>
          <Button variant="outlined" compact icon={RefreshCwIcon} onClick={() => router.reload({ only: ['engine'] })}>
            {t('admin.engine.status.reload')}
          </Button>
        </Callout>
      )}
      <Properties>
        <Property label={t('admin.engine.status.active')}>{runtime.active?.generation ?? none}</Property>
        <Property label={t('admin.engine.status.serving')}>{runtime.serving ?? none}</Property>
        <Property label={t('admin.engine.status.calls')}>{runtime.runningCalls}</Property>
        {runtime.droppedAuditRecords > 0 ? <Property label={t('admin.engine.status.dropped')}>{runtime.droppedAuditRecords}</Property> : null}
      </Properties>
    </Card>
  )
}
