import { BookOpenIcon, DownloadIcon, ExternalLinkIcon, RefreshCwIcon } from 'lucide-react'
import type { PluginCatalogItemView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { StoreBadge, StoreCatalogCard } from '@/store-ui/StorePresentation'
import { StatusChip } from '@/ui/kit'
import { extensionMarkUrl } from './ExtensionMark'

type Props = {
  item: PluginCatalogItemView
  busy: boolean
  onInstall: (item: PluginCatalogItemView) => void
  onPreview: (item: PluginCatalogItemView) => void
}

export function CatalogCard({ item, busy, onInstall, onPreview }: Props) {
  const t = useT()
  const hasShowcase = item.screenshots.length > 0 || item.videoUrl !== null || item.readmeUrl !== null

  return (
    <StoreCatalogCard
      identity={{ name: item.name, icon: extensionMarkUrl(item), heading: 'h2', eyebrow: item.author || 'a.cloud' }}
      description={item.description}
      badges={
        <>
          <StoreBadge>{item.category}</StoreBadge>
          <StoreBadge>{`v${item.version}`}</StoreBadge>
          <StoreBadge>{item.runtime}</StoreBadge>
          <StoreBadge>{`${t('admin.network.minZone')}: ${item.minZone}`}</StoreBadge>
          {item.installed ? <StatusChip tone="success" label={t('admin.store.installedBadge')} /> : null}
        </>
      }
      actions={
        <>
          {hasShowcase ? (
            <Button variant="outlined" compact icon={BookOpenIcon} onClick={() => onPreview(item)}>
              {t('admin.store.preview')}
            </Button>
          ) : null}
          {item.installed && item.homeUrl ? (
            <Button variant="tonal" compact icon={ExternalLinkIcon} href={item.homeUrl}>
              {t('admin.store.openApp')}
            </Button>
          ) : null}
          {!item.installed || item.hasUpdate ? (
            <Button
              variant="filled"
              compact
              icon={item.hasUpdate ? RefreshCwIcon : DownloadIcon}
              disabled={busy}
              onClick={() => onInstall(item)}
            >
              {item.hasUpdate ? t('admin.store.update') : t('admin.store.install')}
            </Button>
          ) : null}
        </>
      }
    />
  )
}
