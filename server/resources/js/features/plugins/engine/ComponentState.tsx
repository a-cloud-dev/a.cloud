import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { StatusChip } from '@/ui/kit'
import type { PluginState } from './pluginState'

export function ComponentState({ state }: { state: PluginState }) {
  const t = useT()

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {state.running !== null ? <StatusChip tone="success" label={t('admin.engine.component.active', { version: state.running })} /> : null}
      {state.stalled !== null ? <StatusChip tone="error" label={t('admin.engine.component.stalled', { version: state.stalled })} /> : null}
      {state.running === null && state.stalled === null ? <StatusChip tone="neutral" label={t('admin.engine.component.inactive')} /> : null}
      {state.ready === null ? null : (
        <>
          <StatusChip tone="warning" label={t('admin.engine.component.ready', { version: state.ready.version })} />
          <Button variant="outlined" compact href={state.ready.reviewHref}>
            {t('admin.engine.component.review')}
          </Button>
        </>
      )}
    </div>
  )
}
