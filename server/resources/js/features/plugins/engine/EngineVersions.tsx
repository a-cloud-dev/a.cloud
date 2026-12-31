import type { ComponentArtifactView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { SelectField } from '@/ui/Fields'
import { encodeSelection, select, shortDigest, type EnginePlugin, type Selection } from './engine'
import { reviewSelection } from './useEngineActions'
import { VersionDetails } from './VersionDetails'

type Props = { plugins: EnginePlugin[]; active: ComponentArtifactView[]; selection: Selection; onSelect: (next: Selection) => void }

export function EngineVersions({ plugins, active, selection, onSelect }: Props) {
  const t = useT()
  if (plugins.length === 0) return null

  return (
    <Card title={t('admin.engine.plugins.versions')} description={t('admin.engine.plugins.versionsBody')}>
      {plugins.map((plugin) => (
        <section key={plugin.id} aria-label={plugin.name} className="grid min-w-0 gap-2">
          <h3 className="min-w-0 text-base font-semibold break-all">{plugin.name}</h3>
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
      <div className="flex justify-end">
        <Button variant="filled" disabled={Object.keys(selection).length === 0} onClick={() => reviewSelection(encodeSelection(selection))}>
          {t('admin.engine.plugins.review')}
        </Button>
      </div>
    </Card>
  )
}
