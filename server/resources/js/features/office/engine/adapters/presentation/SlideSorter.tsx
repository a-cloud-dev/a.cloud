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
  const [selection, select] = useState<{ picked: number | null; dragId: number | null; overId: number | null }>({ picked: null, dragId: null, overId: null })
  const { picked, dragId, overId } = selection
  const [operation, setOperation] = useState<'idle' | 'pending' | 'error'>('idle')
  const pending = operation === 'pending'
  const selected = picked ?? view.slides[view.current]?.id
  const index = view.slides.findIndex((slide) => slide.id === selected)
  const move = async (id: number, to: number) => {
    const from = view.slides.findIndex((slide) => slide.id === id)
    if (pending || readOnly || from < 0 || from === to || !view.slides[to]) return
    select({ picked: id, dragId: null, overId: null })
    surface.current?.focus()
    setOperation('pending')
    try {
      setOperation(await session.run('slide.move', { from, to }) ? 'idle' : 'error')
    } catch {
      setOperation('error')
    }
  }
  const moveSelected = (direction: -1 | 1) => {
    if (selected !== undefined) void move(selected, index + direction)
  }
  const dragging = dragId === null ? -1 : view.slides.findIndex((slide) => slide.id === dragId)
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
          <li
            key={slide.id}
            className={cn(
              'relative min-w-0',
              overId === slide.id && dragging !== position && (dragging < position
                ? 'after:absolute after:inset-y-0 after:-end-2 after:w-0.5 after:rounded-sm after:bg-primary'
                : 'before:absolute before:inset-y-0 before:-start-2 before:w-0.5 before:rounded-sm before:bg-primary'),
            )}
            draggable={!readOnly && !pending}
            onDragStart={(event) => {
              if (readOnly || pending) { event.preventDefault(); return }
              event.dataTransfer.effectAllowed = 'move'
              event.dataTransfer.setData('text/plain', String(slide.id))
              select({ picked: slide.id, dragId: slide.id, overId: null })
            }}
            onDragOver={(event) => {
              if (readOnly || pending || dragId === null || dragId === slide.id) return
              event.preventDefault()
              event.dataTransfer.dropEffect = 'move'
              if (overId !== slide.id) select({ ...selection, overId: slide.id })
            }}
            onDrop={(event) => {
              if (readOnly || pending || dragId === null || dragId === slide.id) return
              event.preventDefault()
              void move(dragId, position)
            }}
            onDragEnd={() => select((previous) => ({ ...previous, dragId: null, overId: null }))}
          >
            <Button
              variant="quiet"
              className={cn('h-auto! w-full flex-col items-stretch gap-1 border p-1.5', slide.id === selected ? 'border-primary bg-selected' : 'border-border')}
              aria-label={t('office.deck.slideN', { n: position + 1 })}
              aria-pressed={slide.id === selected}
              disabled={pending}
              onClick={() => { select({ picked: slide.id, dragId: null, overId: null }); setOperation('idle') }}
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
        <Button compact variant="outlined" icon={ArrowLeftIcon} disabled={pending || readOnly || index < 1} onClick={() => moveSelected(-1)}>{t('office.deck.sorter.earlier')}</Button>
        <Button compact variant="outlined" icon={ArrowRightIcon} disabled={pending || readOnly || index < 0 || index >= view.slides.length - 1} onClick={() => moveSelected(1)}>{t('office.deck.sorter.later')}</Button>
        <Button compact variant="filled" className="ms-auto" disabled={pending || index < 0} onClick={() => void openSlide(index)}>{t('office.deck.sorter.open')}</Button>
      </footer>
    </section>
  )
}
