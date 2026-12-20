import { BookOpenIcon, DownloadIcon, ExternalLinkIcon, PuzzleIcon, RefreshCwIcon } from 'lucide-react'
import type { PluginCatalogItemView } from '@/types/api'
import { useT } from '@/i18n'
import { Frame, MediaFrame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Icon } from '@/ui/Icon'
import { StatusChip } from '@/ui/kit'
import { ExtensionMark, extensionMarkUrl } from './ExtensionMark'

type Props = {
  item: PluginCatalogItemView
  busy: boolean
  onInstall: (item: PluginCatalogItemView) => void
  onPreview: (item: PluginCatalogItemView) => void
}

export function CatalogCard({ item, busy, onInstall, onPreview }: Props) {
  const t = useT()
  const hero = item.screenshots[0] ?? null
  const hasShowcase = item.screenshots.length > 0 || item.videoUrl !== null || item.readmeUrl !== null

  return (
    <Card label={item.name} flush className="flex flex-col overflow-hidden *:grow">
      <div className="flex h-full flex-col">
        {hero ? (
          <Frame tone="muted" className="mx-3 mt-1 overflow-hidden">
            <MediaFrame src={hero} alt="" className="aspect-video max-h-44 w-full rounded-none border-0 object-cover object-top" />
          </Frame>
        ) : null}
        <header className="flex items-start gap-3 p-3">
          <Frame className="flex size-10 shrink-0 items-center justify-center text-muted-foreground">
            {extensionMarkUrl(item) ? <ExtensionMark item={item} size={24} /> : <Icon icon={PuzzleIcon} size={20} />}
          </Frame>
          <div className="min-w-0">
            <h2 className="break-words text-base font-semibold">{item.name}</h2>
            <p className="text-xs text-muted-foreground">{t('admin.store.byPublisher', { author: item.author || 'a.cloud' })}</p>
          </div>
        </header>
        <p className="px-3 pb-3 text-sm text-muted-foreground">{item.description}</p>
        <div className="mt-auto flex flex-wrap items-center gap-1.5 px-3 pb-3">
          {item.category ? <StatusChip tone="neutral" label={item.category} /> : null}
          <StatusChip tone="neutral" label={`v${item.version}`} />
          <StatusChip tone="neutral" label={item.builtin ? t('admin.store.suitePlugin') : item.runtime} />
          <StatusChip tone="neutral" label={`${t('admin.network.minZone')}: ${item.minZone}`} />
          {item.installed ? <StatusChip tone={item.enabled ? 'success' : 'neutral'} label={item.enabled ? t('admin.store.installedBadge') : t('admin.store.disabled')} /> : null}
        </div>
        <div className="flex flex-wrap items-center justify-end gap-1.5 border-t border-border px-3 py-2">
            {hasShowcase ? (
            <Button variant="outlined" compact icon={BookOpenIcon} onClick={() => onPreview(item)}>
                {t('admin.store.preview')}
            </Button>
            ) : null}
            {item.installed && item.enabled && item.homeUrl ? (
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
    </Card>
  )
}
