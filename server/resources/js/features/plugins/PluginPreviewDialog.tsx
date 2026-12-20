import { useReducer } from 'react'
import { ChevronLeftIcon, ChevronRightIcon, ExternalLinkIcon } from 'lucide-react'
import type { PluginCatalogItemView } from '@/types/api'
import { useT } from '@/i18n'
import { Frame, MediaFrame } from '@/ui/Box'
import { Button, IconButton } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Markdown } from '@/ui/Markdown'
import { PanelTabs } from '@/ui/PanelTabs'
import { Skeleton } from '@/ui/Skeleton'
import { StatusChip } from '@/ui/kit'
import { ExtensionMark } from './ExtensionMark'

type PreviewTab = 'gallery' | 'video' | 'readme'

type Props = {
  item: PluginCatalogItemView
  readme: string | null
  readmeLoading: boolean
  readmeFailed: boolean
  onClose: () => void
}

type State = {
  tab: PreviewTab
  index: number
}

function initialTab(item: PluginCatalogItemView): PreviewTab {
  if (item.screenshots.length > 0) return 'gallery'
  if (item.videoUrl) return 'video'
  return 'readme'
}

function merge(state: State, patch: Partial<State>): State {
  return { ...state, ...patch }
}

export function PluginPreviewDialog({ item, readme, readmeLoading, readmeFailed, onClose }: Props) {
  const t = useT()
  const [state, patch] = useReducer(merge, item, (current) => ({ tab: initialTab(current), index: 0 }))
  const tabs: { id: PreviewTab; label: string }[] = []
  if (item.screenshots.length > 0) {
    tabs.push({ id: 'gallery', label: `${t('admin.store.preview.gallery')} (${item.screenshots.length})` })
  }
  if (item.videoUrl) {
    tabs.push({ id: 'video', label: t('admin.store.preview.video') })
  }
  if (item.readmeUrl) {
    tabs.push({ id: 'readme', label: t('admin.store.preview.readme') })
  }

  const total = item.screenshots.length
  const safeIndex = total > 0 ? Math.min(state.index, total - 1) : 0
  const activeShot = item.screenshots[safeIndex] ?? null

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={item.name}
      description={item.description}
      width={880}
      fullOnPhone
      focusFirstField={false}
      actions={
        <>
          {item.enabled && item.homeUrl ? (
            <Button variant="filled" icon={ExternalLinkIcon} href={item.homeUrl}>
              {t('admin.store.openApp')}
            </Button>
          ) : null}
          <Button variant="outlined" onClick={onClose}>
            {t('admin.store.preview.close')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center gap-1.5">
          <ExtensionMark item={item} />
          <StatusChip tone={item.enabled ? 'success' : 'neutral'} label={`v${item.version}`} />
          <StatusChip tone="neutral" label={item.author} />
          <StatusChip tone="neutral" label={`${t('admin.network.minZone')}: ${item.minZone}`} />
        </div>

        {tabs.length > 1 ? (
          <PanelTabs
            value={state.tab}
            onChange={(next) => {
              if (next === 'gallery' || next === 'video' || next === 'readme') {
                patch({ tab: next })
              }
            }}
            tabs={tabs}
          />
        ) : null}

        {state.tab === 'gallery' && activeShot ? (
          <div className="flex flex-col gap-3">
            <Frame tone="muted" className="relative overflow-hidden">
              <MediaFrame src={activeShot} alt={`${item.name} ${safeIndex + 1}`} className="aspect-video w-full border-0 object-contain" />
              {total > 1 ? (
                <div className="flex items-center justify-between border-t border-border bg-background px-3 py-1.5">
                  <IconButton
                    icon={ChevronLeftIcon}
                    label={t('admin.store.preview.previous')}
                    small
                    onClick={() => patch({ index: (safeIndex - 1 + total) % total })}
                  />
                  <span className="text-xs text-muted-foreground">
                    {safeIndex + 1} / {total}
                  </span>
                  <IconButton
                    icon={ChevronRightIcon}
                    label={t('admin.store.preview.next')}
                    small
                    onClick={() => patch({ index: (safeIndex + 1) % total })}
                  />
                </div>
              ) : null}
            </Frame>
            {total > 1 ? (
              <div className="grid grid-cols-3 gap-2 sm:grid-cols-5">
                {item.screenshots.map((shot, idx) => (
                  <Button
                    key={shot}
                    variant={idx === safeIndex ? 'tonal' : 'outlined'}
                    compact
                    className="h-auto p-1"
                    onClick={() => patch({ index: idx })}
                  >
                    <MediaFrame src={shot} alt={`${item.name} ${idx + 1}`} className="aspect-video w-full border-0 object-cover object-top" />
                  </Button>
                ))}
              </div>
            ) : null}
          </div>
        ) : null}

        {state.tab === 'video' && item.videoUrl ? (
          <Frame tone="muted" className="overflow-hidden">
            <video src={item.videoUrl} controls muted loop playsInline className="aspect-video w-full bg-background" />
          </Frame>
        ) : null}

        {state.tab === 'readme' ? (
          <Frame tone="card" className="scroll-thin max-h-96 overflow-y-auto p-4 text-sm">
            {readmeLoading ? (
              <div className="flex flex-col gap-2" aria-label={t('admin.store.preview.loading')}>
                <Skeleton className="h-5 w-1/3" />
                <Skeleton className="h-4 w-full" />
                <Skeleton className="h-4 w-5/6" />
              </div>
            ) : readmeFailed ? (
              <p className="text-muted-foreground">{t('admin.store.preview.readmeFailed')}</p>
            ) : (
              <Markdown text={readme ?? ''} />
            )}
          </Frame>
        ) : null}
      </div>
    </Dialog>
  )
}
