import { useId, useState } from 'react'
import { ArrowLeftIcon, ArrowRightIcon, EyeOffIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { cn } from '@/ui/cn'
import { useFocusWhen } from '@/ui/hooks/useFocusWhen'
import type { AdapterContext } from '@/ui/editor/adapter'
import { SlideImage } from './SlideImage'
import { thumbScale } from './model'
import { useDeckView } from './useDeckView'

export const SLIDE_SORTER = 'presentation.sorter'

type Props = Pick<AdapterContext, 'session' | 'readOnly'> & { onClose: () => void }

export function SlideSorter({ session, readOnly, onClose }: Props) {
  const t = useT()
  const view = useDeckView(session)
  const surface = useFocusWhen<HTMLElement>(true, true)
  const titleId = useId()
  const [picked, setPicked] = useState<number | null>(null)
  const [operation, setOperation] = useState<'idle' | 'pending' | 'error'>('idle')
  const pending = operation === 'pending'
  const selected = picked ?? view.slides[view.current]?.id
  const index = view.slides.findIndex((slide) => slide.id === selected)
  const move = async (direction: -1 | 1) => {
    const to = index + direction
    if (pending || readOnly || index < 0 || !view.slides[to] || selected === undefined) return
    setPicked(selected)
    surface.current?.focus()
    setOperation('pending')
    try {
      setOperation(await session.run('slide.move', { from: index, to }) ? 'idle' : 'error')
    } catch {
      setOperation('error')
    }
  }
  const openSlide = async (target: number) => {
    if (pending || target < 0) return
    if (target === view.current || await session.run('slide.go', { index: target })) onClose()
  }
  return (
    <section
      ref={surface}
      aria-labelledby={titleId}
      tabIndex={-1}
      className="flex min-w-0 flex-1 flex-col bg-muted outline-none"
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.preventDefault()
          event.stopPropagation()
          onClose()
        }
      }}
    >
      <header className="flex flex-wrap items-start justify-between gap-3 border-b border-border bg-background px-4 py-3 sm:px-6">
        <div>
          <h2 id={titleId} className="text-sm font-semibold text-foreground">{t('office.deck.sorter')}</h2>
          <p className="text-xs text-muted-foreground">{t('office.deck.sorter.description')}</p>
        </div>
        <Button compact variant="quiet" onClick={onClose}>{t('office.deck.sorter.close')}</Button>
      </header>
      {operation === 'error' && <p role="alert" className="mb-2 text-sm text-destructive">{t('office.deck.sorter.error')}</p>}
      <ol role="list" className="mx-auto grid list-none min-h-0 w-full max-w-6xl flex-1 auto-rows-min grid-cols-2 gap-3 overflow-y-auto p-4 sm:grid-cols-3 sm:p-6 lg:grid-cols-4">
        {view.slides.map((slide, position) => (
          <li key={slide.id} className="min-w-0">
            <Button
              variant="quiet"
              className={cn('h-auto! w-full flex-col items-stretch gap-1 border p-1.5', slide.id === selected ? 'border-primary bg-selected' : 'border-border')}
              aria-label={t('office.deck.slideN', { n: position + 1 })}
              aria-pressed={slide.id === selected}
              disabled={pending}
              onClick={() => { setPicked(slide.id); setOperation('idle') }}
              onDoubleClick={() => void openSlide(position)}
            >
              <span className={cn('flex justify-center overflow-hidden rounded-sm border border-border bg-background [&>canvas]:h-auto! [&>canvas]:max-w-full', slide.hidden && 'opacity-50')}>
                <SlideImage session={session} page={position} scale={thumbScale(272, view.slideSize)} slide={view.slideSize} revision={view.revision} />
              </span>
              <span className="flex items-center gap-1 truncate px-1 text-start text-xs text-muted-foreground">
                <span>{position + 1}</span>
                {slide.hidden && <EyeOffIcon className="size-3" aria-label={t('office.deck.sorter.hidden')} />}
                {slide.name && <span className="truncate">{slide.name}</span>}
              </span>
            </Button>
          </li>
        ))}
      </ol>
      <footer className="flex flex-wrap gap-2 border-t border-border bg-background px-4 py-3 sm:px-6">
        <Button compact variant="outlined" icon={ArrowLeftIcon} disabled={pending || readOnly || index < 1} onClick={() => void move(-1)}>{t('office.deck.sorter.earlier')}</Button>
        <Button compact variant="outlined" icon={ArrowRightIcon} disabled={pending || readOnly || index < 0 || index >= view.slides.length - 1} onClick={() => void move(1)}>{t('office.deck.sorter.later')}</Button>
        <Button compact variant="filled" className="ms-auto" disabled={pending || index < 0} onClick={() => void openSlide(index)}>{t('office.deck.sorter.open')}</Button>
      </footer>
    </section>
  )
}
