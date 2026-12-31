import type { ComponentArtifactView } from '@/types/api'
import { useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { Switch } from '@/ui/Fields'
import type { Ask } from './confirm'
import { shownVersion, type EnginePlugin } from './engine'
import type { EngineActions } from './useEngineActions'
import { VersionState } from './VersionState'

type Props = { plugins: EnginePlugin[]; active: ComponentArtifactView[]; actions: EngineActions; ask: Ask }

export function EnginePlugins({ plugins, active, actions, ask }: Props) {
  const t = useT()

  const toggle = (plugin: EnginePlugin, enabled: boolean) => {
    const save = () => actions.run('put', `/admin/plugins/${encodeURIComponent(plugin.id)}/component-desired`, { enabled })
    if (enabled) return save()
    ask({
      title: t('admin.engine.plugins.disableTitle', { name: plugin.name }),
      description: t('admin.engine.plugins.disableBody'),
      confirmLabel: t('admin.engine.plugins.disable'),
      run: save,
    })
  }

  return (
    <Card title={t('admin.engine.plugins.title')} description={t('admin.engine.plugins.body')}>
      {plugins.length === 0 ? <p className="text-sm text-muted-foreground">{t('admin.engine.plugins.empty')}</p> : null}
      <ul className="min-w-0 divide-y divide-border">
        {plugins.map((plugin) => {
          const version = shownVersion(plugin, active)
          return (
            <li key={plugin.id} className="flex items-center justify-between gap-3 py-2">
              <div className="min-w-0">
                <p className="text-sm font-medium break-words">{plugin.name}</p>
                {version ? <VersionState version={version} active={active} /> : null}
              </div>
              <Switch label={t('admin.engine.plugins.enable', { name: plugin.name })} checked={plugin.enabled} disabled={actions.busy} onChange={(enabled) => toggle(plugin, enabled)} />
            </li>
          )
        })}
      </ul>
    </Card>
  )
}
