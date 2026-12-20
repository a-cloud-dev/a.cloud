import { useReducer } from 'react'
import { ExternalLinkIcon } from 'lucide-react'
import type { PluginCatalogItemView } from '@/types/api'
import { useLocale, useT } from '@/i18n'
import { Frame } from '@/ui/Box'
import { StoreMediaFrame, StoreMediaGallery } from '@/store-ui/StorePresentation'
import { Button } from '@/ui/Button'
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
  const locale = useLocale()
  const [state, patch] = useReducer(merge, item, (current) => ({ tab: initialTab(current) }))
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
          {item.homeUrl ? (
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

        {item.screenshots.length > 0 ? (
          <div hidden={state.tab !== 'gallery'}>
            <StoreMediaGallery name={item.name} screenshots={item.screenshots}
              labels={{
                region: `${item.name} · ${t('admin.store.preview.gallery')}`,
                choose: t('admin.store.preview.gallery'),
                screenshot: (index) => `${t('admin.store.preview.gallery')} ${index + 1}`,
                screenshotAlt: (index) => `${item.name} · ${index + 1}`,
                demo: t('admin.store.preview.video'),
                play: t('admin.store.preview.video'),
                previous: t('admin.store.preview.previous'),
                next: t('admin.store.preview.next'),
                unavailable: locale === 'de' ? 'Diese Vorschau konnte nicht geladen werden.' : 'This preview could not be loaded.',
              }} />
          </div>
        ) : null}

        {state.tab === 'video' && item.videoUrl ? (
          <StoreMediaFrame>
            <video src={item.videoUrl} controls muted loop playsInline />
          </StoreMediaFrame>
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
