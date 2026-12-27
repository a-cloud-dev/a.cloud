import { useState, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { Lightbox, type LightboxPicture } from './Lightbox'
import { ScrollArrows } from './ScrollArrows'
import { cn } from './shadcn/utils'
import { Thumbnail } from './Thumbnail'
import { moveAmongButtons, useScrollReach } from './hooks/useScrollReach'

type Props = { pictures: readonly LightboxPicture[]; label: string; lead?: ReactNode }

export function Gallery({ pictures, label, lead }: Props) {
  const t = useT()
  const [open, setOpen] = useState<number | null>(null)
  const count = pictures.length + (lead ? 1 : 0)
  const { ref, reach, scroll } = useScrollReach(count)
  const isAlone = count === 1
  const slide = cn('shrink-0 snap-start', isAlone ? 'w-full' : 'h-52 max-w-[85%] md:h-96')
  return (
    <div role="group" aria-label={t('store.screenshots')} className="relative min-w-0">
      <ul ref={ref} onKeyDown={moveAmongButtons} className="m-0 flex -mx-1 my-0 list-none snap-x snap-mandatory scroll-px-1 gap-3 overflow-x-auto p-1">
        {lead ? <li className={cn(slide, !isAlone && 'aspect-16/10')}>{lead}</li> : null}
        {pictures.map((picture, index) => (
          <li key={picture.src} className={slide}>
            <button type="button" aria-label={t('store.openPicture', { position: index + 1, total: pictures.length })} onClick={() => setOpen(index)} className={cn('block cursor-zoom-in overflow-hidden rounded-md border border-border bg-muted p-0 outline-none focus-visible:ring-3 focus-visible:ring-ring', isAlone ? 'w-full' : 'h-full')}>
              <Thumbnail src={picture.src} alt={picture.alt} className={cn('ring-0', isAlone ? 'h-auto w-full' : 'h-full w-auto max-w-full')} />
            </button>
          </li>
        ))}
      </ul>
      <ScrollArrows reach={reach} back={t('store.previousPicture')} forward={t('store.nextPicture')} onScroll={scroll} />
      {open === null ? null : <Lightbox pictures={pictures} index={open} label={label} onIndex={setOpen} onClose={() => setOpen(null)} />}
    </div>
  )
}
