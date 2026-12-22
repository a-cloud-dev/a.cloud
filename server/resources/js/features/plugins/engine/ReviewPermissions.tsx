import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { StatusChip } from '@/ui/kit'
import { capabilityMessage, type Requirement } from './engine'
import type { EngineActions } from './useEngineActions'

export function ReviewPermissions({ requirements, names, actions }: { requirements: Requirement[]; names: ReadonlyMap<string, string>; actions: EngineActions }) {
  const t = useT()
  if (requirements.length === 0) return <p className="text-sm text-muted-foreground">{t('admin.engine.review.noPermissions')}</p>

  return (
    <ul className="divide-y divide-border">
      {requirements.map((item) => {
        const name = names.get(item.plugin) ?? item.plugin
        const meaning = t(capabilityMessage(item.capability), { resource: item.resource ?? '' })
        return (
          <li key={`${item.plugin}:${item.capability}:${item.resource ?? ''}`} className="flex flex-wrap items-center justify-between gap-2 py-2">
            <div className="min-w-0">
              <p className="text-sm">
                <span className="font-medium">{name}</span>: {meaning}
              </p>
              <p className="break-all font-mono text-xs text-muted-foreground">
                {item.capability}
                {item.resource === null ? '' : ` ${item.resource}`}
              </p>
            </div>
            {!item.supported ? (
              <div className="flex flex-col items-end gap-0.5">
                <StatusChip tone="warning" label={t('admin.engine.unsupported')} />
                <span className="text-xs text-muted-foreground">{t('admin.engine.unsupportedHint')}</span>
              </div>
            ) : item.granted ? (
              <StatusChip tone="success" label={t('admin.engine.allowed')} />
            ) : (
              <Button
                variant="outlined"
                compact
                disabled={actions.busy}
                aria-label={t('admin.engine.allowNamed', { what: `${name}, ${item.capability} ${item.resource ?? ''}`.trim() })}
                onClick={() => actions.run('put', '/admin/plugins/components/grants', { plugin: item.plugin, digest: item.digest, capability: item.capability, resource: item.resource, granted: true })}
              >
                {t('admin.engine.allow')}
              </Button>
            )}
          </li>
        )
      })}
    </ul>
  )
}
