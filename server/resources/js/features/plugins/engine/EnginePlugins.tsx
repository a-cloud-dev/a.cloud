import type { ComponentArtifactView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { SelectField, Switch } from '@/ui/Fields'
import type { Ask } from './confirm'
import { encodeSelection, select, shortDigest, type EnginePlugin, type Selection } from './engine'
import { reviewSelection, type EngineActions } from './useEngineActions'
import { VersionDetails } from './VersionDetails'

type Props = {
  plugins: EnginePlugin[]
  active: ComponentArtifactView[]
  selection: Selection
  onSelect: (next: Selection) => void
  actions: EngineActions
  ask: Ask
}

export function EnginePlugins({ plugins, active, selection, onSelect, actions, ask }: Props) {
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
      {plugins.map((plugin) => (
        <section key={plugin.id} aria-label={plugin.name} className="grid min-w-0 gap-2">
          <div className="flex items-center justify-between gap-3">
            <h3 className="min-w-0 break-all text-base font-semibold">{plugin.name}</h3>
            <Switch label={t('admin.engine.plugins.enable', { name: plugin.name })} checked={plugin.enabled} disabled={actions.busy} onChange={(enabled) => toggle(plugin, enabled)} />
          </div>
          <div className="max-w-sm">
            <SelectField label={t('admin.engine.plugins.choose', { name: plugin.name })} value={selection[plugin.id] ?? ''} onChange={(event) => onSelect(select(selection, plugin.id, event.target.value))}>
              <option value="">{t('admin.engine.plugins.leftOut')}</option>
              {plugin.versions.map((version) => (
                <option key={version.digest} value={version.digest}>{`${version.version} (${shortDigest(version.digest)})`}</option>
              ))}
            </SelectField>
          </div>
          {plugin.versions.map((version) => (
            <VersionDetails key={version.digest} version={version} active={active} />
          ))}
        </section>
      ))}
      {plugins.length === 0 ? null : (
        <div className="flex justify-end">
          <Button variant="filled" disabled={Object.keys(selection).length === 0} onClick={() => reviewSelection(encodeSelection(selection))}>
            {t('admin.engine.plugins.review')}
          </Button>
        </div>
      )}
    </Card>
  )
}
