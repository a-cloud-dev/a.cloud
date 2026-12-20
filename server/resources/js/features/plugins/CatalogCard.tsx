import { DownloadIcon, ExternalLinkIcon, RefreshCwIcon } from 'lucide-react'
import type { PluginCatalogItemView } from '@/types/api'
import { useLocale, useT } from '@/i18n'
import { Frame, MediaFrame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { StatusChip } from '@/ui/kit'
import { categoryLabel, pluginDescription } from './pluginShowcase'
import { PluginBrand } from './PluginBrand'

type Props = {
  item: PluginCatalogItemView
  busy: boolean
  onInstall: (item: PluginCatalogItemView) => void
  onPreview: (item: PluginCatalogItemView) => void
}

export function CatalogCard({ item, busy, onInstall, onPreview }: Props) {
  const t = useT()
  const locale = useLocale()
  const hero = item.screenshots[0] ?? null
  const category = categoryLabel(item.category)

  return (
    <Card label={item.name} flush className="flex flex-col overflow-hidden *:grow">
      <div className="flex h-full flex-col">
        <header className="flex items-center gap-3 px-3 pt-1 pb-3">
          <PluginBrand item={item} />
          <div className="min-w-0">
            <h4 className="m-0 break-words text-base font-semibold">{item.name}</h4>
            <p className="m-0 text-xs text-muted-foreground">{t('admin.store.byPublisher', { author: item.author || 'a.cloud' })}</p>
          </div>
        </header>
        {hero ? (
          <Frame tone="muted" className="mx-3 mb-3 overflow-hidden">
            <MediaFrame src={hero} alt="" className="aspect-video max-h-56 w-full rounded-none border-0 object-cover object-top" />
          </Frame>
        ) : null}
        <p className="line-clamp-2 px-3 text-sm text-muted-foreground">{pluginDescription(item, locale)}</p>
        <div className="mt-auto flex flex-wrap items-center gap-1.5 px-3 py-3">
          {item.category ? <StatusChip tone="neutral" label={category ? t(category) : item.category} /> : null}
          <StatusChip tone="neutral" label={`v${item.version}`} />
          {item.installed ? <StatusChip tone={item.enabled ? 'success' : 'neutral'} label={item.enabled ? t('admin.store.installedBadge') : t('admin.store.disabled')} /> : null}
        </div>
        <div className="flex flex-wrap items-center justify-between gap-1.5 border-t border-border px-3 py-2">
          <Button variant="text" compact onClick={() => onPreview(item)}>{t('admin.store.details')}</Button>
          {item.installed && item.enabled && item.homeUrl ? (
            <Button variant="tonal" compact icon={ExternalLinkIcon} href={item.homeUrl}>{t('admin.store.openApp')}</Button>
          ) : null}
          {!item.installed || item.hasUpdate ? (
            <Button variant="filled" compact icon={item.hasUpdate ? RefreshCwIcon : DownloadIcon} disabled={busy} onClick={() => onInstall(item)}>
              {item.hasUpdate ? t('admin.store.update') : t('admin.store.install')}
            </Button>
          ) : null}
        </div>
      </div>
    </Card>
  )
}
