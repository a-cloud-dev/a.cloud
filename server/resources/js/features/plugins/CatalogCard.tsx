import { BookOpenIcon, DownloadIcon, ExternalLinkIcon, RefreshCwIcon } from 'lucide-react'
import type { PluginCatalogItemView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { StatusChip } from '@/ui/kit'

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
    <Card
      title={item.name}
      description={item.description}
      actions={
        item.iconUrl ? (
          <img src={item.iconUrl} alt="" width={32} height={32} className="size-8 shrink-0 rounded-sm object-contain" />
        ) : undefined
      }
    >
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-1.5">
          <StatusChip tone={item.installed ? 'success' : 'neutral'} label={`v${item.version}`} />
          <StatusChip tone="neutral" label={item.runtime} />
          <StatusChip tone="neutral" label={`${t('admin.network.minZone')}: ${item.minZone}`} />
          {item.installed ? <StatusChip tone="success" label={t('admin.store.installedBadge')} /> : null}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2">
          <StatusChip tone="neutral" label={item.author || 'a.cloud'} />
          <div className="flex flex-wrap items-center gap-1.5">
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
          </div>
        </div>
      </div>
    </Card>
  )
}
