import { BookOpenIcon, ExternalLinkIcon, PlayCircleIcon, Settings2Icon, Trash2Icon } from 'lucide-react'
import type { PluginCatalogItemView } from '@/types/api'
import { useT } from '@/i18n'
import { Frame, MediaFrame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Switch } from '@/ui/Fields'
import { Icon } from '@/ui/Icon'
import { StatusChip } from '@/ui/kit'
import { ComponentState } from './engine/ComponentState'
import type { PluginState } from './engine/pluginState'
import { ExtensionMark, extensionMarkUrl } from './ExtensionMark'

type Props = {
  item: PluginCatalogItemView
  collection?: PluginCatalogItemView | undefined
  busy: boolean
  onToggle: (item: PluginCatalogItemView, enabled: boolean) => void
  onConfigure: (pluginId: string) => void
  onRemove: (item: PluginCatalogItemView) => void
  onPreview: (item: PluginCatalogItemView) => void
  onManage?: () => void
  component?: PluginState | undefined
}

export function SuiteCard({ item, collection, busy, onToggle, onConfigure, onRemove, onPreview, onManage, component }: Props) {
  const t = useT()
  const managed = item.builtin ? collection : item
  const hasShowcase = item.screenshots.length > 0 || item.videoUrl !== null || item.readmeUrl !== null
  const hero = item.screenshots[0] ?? null
  const isFirstParty = item.builtin && item.author === 'a-cloud-dev/plugins'

  return (
    <Card
      title={item.name}
      description={item.description}
      actions={extensionMarkUrl(item) ? <ExtensionMark item={item} /> : undefined}
    >
      <div className="flex flex-col gap-3">
        {hero ? (
          <Frame tone="muted" className="relative overflow-hidden">
            <MediaFrame src={hero} alt={item.name} className="aspect-video w-full border-0 object-cover object-top" />
            {item.videoUrl ? (
              <div className="absolute right-2 bottom-2 inline-flex items-center gap-1 rounded-full bg-background/90 px-2.5 py-1 text-xs font-medium text-foreground shadow-xs">
                <Icon icon={PlayCircleIcon} size={14} />
                <span>{t('admin.store.preview.video')}</span>
              </div>
            ) : null}
          </Frame>
        ) : null}

        <div className="flex flex-wrap items-center gap-1.5">
          {component ? null : <StatusChip tone={item.enabled ? 'success' : 'neutral'} label={`v${item.version}`} />}
          <StatusChip tone="neutral" label={isFirstParty ? t('admin.store.suitePlugin') : item.runtime} />
          <StatusChip tone="neutral" label={`${t('admin.network.minZone')}: ${item.minZone}`} />
        </div>

        {component ? <ComponentState state={component} /> : null}

        <div className="flex flex-wrap items-center justify-between gap-2">
          {item.builtin && !isFirstParty ? (
            <StatusChip tone="neutral" label={t('admin.store.builtin')} />
          ) : item.runtime === 'component' ? (
            <Button variant="outlined" compact onClick={onManage}>
              {t('admin.engine.manage')}
            </Button>
          ) : (
            <Switch
              label={t('admin.sso.enabled')}
              checked={item.enabled}
              disabled={busy}
              onChange={(enabled) => onToggle(item, enabled)}
            />
          )}

          <div className="flex flex-wrap items-center gap-1.5">
            {hasShowcase ? (
              <Button variant="outlined" compact icon={BookOpenIcon} onClick={() => onPreview(item)}>
                {t('admin.store.preview')}
              </Button>
            ) : null}
            {item.homeUrl ? (
              <Button variant="tonal" compact icon={ExternalLinkIcon} href={item.homeUrl}>
                {t('admin.store.openApp')}
              </Button>
            ) : null}
            {collection?.enabled && item.enabled ? (
              <Button variant="text" compact href={`/apps/${item.id}/collections`}>
                {t('admin.store.collections')}
              </Button>
            ) : null}
            {managed ? (
              <>
                <Button variant="outlined" compact icon={Settings2Icon} disabled={busy} onClick={() => onConfigure(item.id)}>
                  {t('admin.store.configure')}
                </Button>
                <Button variant="text" compact icon={Trash2Icon} disabled={busy} onClick={() => onRemove(managed)}>
                  {collection ? t('admin.store.removeCollections') : t('admin.sso.delete')}
                </Button>
              </>
            ) : null}
          </div>
        </div>
      </div>
    </Card>
  )
}
