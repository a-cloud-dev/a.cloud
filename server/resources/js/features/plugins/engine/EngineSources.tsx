import type { ComponentSourceView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { Switch } from '@/ui/Fields'
import { Properties, Property } from '@/ui/kit'
import type { Ask } from './confirm'
import type { EngineActions } from './useEngineActions'

type Props = { sources: ComponentSourceView[]; actions: EngineActions; ask: Ask }

export function EngineSources({ sources, actions, ask }: Props) {
  const t = useT()
  const format = useFormat()

  const change = (source: ComponentSourceView, trusted: boolean) => {
    const save = () => actions.run('put', `/admin/store/registries/${encodeURIComponent(source.registry)}/component-trust`, { trusted })
    if (trusted) return save()
    const managed = source.managedApps.length === 0 ? '' : ` ${t('admin.engine.sources.distrustManaged', { apps: format.list(source.managedApps) })}`
    ask({
      title: t('admin.engine.sources.distrustTitle', { name: source.name }),
      description: `${t('admin.engine.sources.distrustBody')}${managed}`,
      confirmLabel: t('admin.engine.sources.distrust'),
      run: save,
    })
  }

  return (
    <Card title={t('admin.engine.sources.title')} description={t('admin.engine.sources.body')}>
      {sources.length === 0 ? <p className="text-sm text-muted-foreground">{t('admin.engine.sources.empty')}</p> : null}
      <ul className="min-w-0 divide-y divide-border">
        {sources.map((source) => (
          <li key={source.registry} className="flex items-center justify-between gap-3 py-2">
            <p className="min-w-0 text-sm font-medium break-words">{source.name}</p>
            <Switch label={t('admin.engine.sources.trust', { name: source.name })} checked={source.trusted} disabled={actions.busy} onChange={(trusted) => change(source, trusted)} />
          </li>
        ))}
      </ul>
    </Card>
  )
}

export function SourceKeys({ sources }: { sources: ComponentSourceView[] }) {
  const t = useT()
  if (sources.length === 0) return null
  return (
    <Card title={t('admin.engine.sources.keys')}>
      <Properties fits>
        {sources.map((source) => (
          <Property key={source.registry} label={source.name}>
            <code className="font-mono text-xs break-all">{source.key}</code>
          </Property>
        ))}
      </Properties>
    </Card>
  )
}
