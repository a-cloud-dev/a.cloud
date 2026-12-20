import { useState } from 'react'
import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Frame, MediaFrame } from '@/ui/Box'
import { Button, IconButton } from '@/ui/Button'
import type { PluginCatalogItemView } from '@/types/api'

export function PluginMedia({ item }: { item: PluginCatalogItemView }) {
  const t = useT()
  const [picked, setPicked] = useState(0)
  const total = item.screenshots.length
  const video = item.videoUrl
  const options = total + Number(Boolean(video))
  if (options === 0) return null
  const index = Math.min(picked, options - 1)
  const selectedShot = item.screenshots[index]
  const label = (position: number) => t('admin.store.details.screenshot', { name: item.name, number: position + 1 })
  return (
    <section aria-label={t('admin.store.details.media')} className="grid gap-3">
      <Frame tone="muted" className="overflow-hidden">
        {selectedShot ? (
          <MediaFrame src={selectedShot} alt={label(index)} className="aspect-video w-full rounded-none border-0 object-contain" />
        ) : video ? (
          <video src={video} poster={item.screenshots[0]} aria-label={t('admin.store.preview.video')} controls muted playsInline preload="none" className="aspect-video w-full bg-background" />
        ) : null}
        {options > 1 ? (
          <div className="flex items-center justify-between border-t border-border bg-background px-3 py-1.5">
            <IconButton icon={ChevronLeftIcon} label={t('admin.store.preview.previous')} small onClick={() => setPicked((index - 1 + options) % options)} />
            <span className="text-xs text-muted-foreground" aria-live="polite">
              {selectedShot ? `${index + 1} / ${total}` : t('admin.store.preview.video')}
            </span>
            <IconButton icon={ChevronRightIcon} label={t('admin.store.preview.next')} small onClick={() => setPicked((index + 1) % options)} />
          </div>
        ) : null}
      </Frame>
      {options > 1 ? (
        <div className="grid grid-cols-3 gap-2 sm:grid-cols-5">
          {item.screenshots.map((shot, position) => (
            <Button key={`${shot}:${position}`} aria-pressed={index === position} variant={index === position ? 'tonal' : 'outlined'} compact className="h-auto! p-1!" onClick={() => setPicked(position)}>
              <MediaFrame src={shot} alt={label(position)} className="aspect-video w-full border-0 object-cover" />
            </Button>
          ))}
          {video ? (
            <Button aria-pressed={index === total} variant={index === total ? 'tonal' : 'outlined'} compact className="h-auto! min-h-control whitespace-normal p-1!" onClick={() => setPicked(total)}>
              {t('admin.store.preview.video')}
            </Button>
          ) : null}
        </div>
      ) : null}
    </section>
  )
}
