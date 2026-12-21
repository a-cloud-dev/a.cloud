import { useRef, useState, type DragEvent, type KeyboardEvent } from 'react'
import { CopyIcon, EyeOffIcon, PlusIcon, Trash2Icon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { ContextMenu, type MenuEntry } from '@/ui/Menu'
import { cn } from '@/ui/cn'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { ResizablePane, usePaneWidth } from '@/ui/ResizablePane'
import type { AdapterContext } from '@/ui/editor/adapter'
import { runCommand } from '@/ui/editor/model/run'
import { SlideImage } from './SlideImage'
import { thumbScale } from './model'
import { useDeckView } from './useDeckView'

const MIN_RAIL = 168
const DEFAULT_RAIL = 208
const MAX_RAIL = 340
const CHROME_PX = 40

type InsertSide = 'before' | 'after'
type Marker = { slide: number; side: InsertSide }

function insertion(event: DragEvent<HTMLElement>, from: number, over: number): { side: InsertSide; to: number } {
  const box = event.currentTarget.getBoundingClientRect()
  const side = event.clientY < box.top + box.height / 2 ? 'before' : 'after'
  const gap = over + (side === 'after' ? 1 : 0)
  return { side, to: gap > from ? gap - 1 : gap }
}

export function SlideRail({ session, readOnly }: AdapterContext) {
  const t = useT()
  const narrow = useIsPhone()
  const railWidth = usePaneWidth('slides-rail', DEFAULT_RAIL, MIN_RAIL, MAX_RAIL)
  const view = useDeckView(session)
  const scale = thumbScale(Math.max(120, (narrow ? DEFAULT_RAIL : railWidth) - CHROME_PX), view.slideSize)
  const thumbnails = useRef(new Map<number, HTMLButtonElement>())
  const dragged = useRef<number | null>(null)
  const [marker, setMarker] = useState<Marker | null>(null)
  const run = (id: string, params: Record<string, unknown> = {}) => runCommand(session, id, params)
  const entries = (index: number): MenuEntry[] => [
    { id: 'new', label: t('office.deck.newSlide'), icon: PlusIcon, disabled: readOnly, onSelect: () => run('slide.new') },
    { id: 'duplicate', label: t('office.deck.duplicateSlide'), icon: CopyIcon, disabled: readOnly, onSelect: () => run('slide.duplicate', { index }) },
    { id: 'hide', label: view.slides[index]?.hidden ? t('office.deck.showSlide') : t('office.deck.hideSlide'), icon: EyeOffIcon, disabled: readOnly, onSelect: () => run('slide.hide', { index }) },
    { kind: 'separator', id: 'sep' },
    { id: 'delete', label: t('office.deck.deleteSlide'), icon: Trash2Icon, danger: true, disabled: readOnly || view.slides.length < 2, onSelect: () => run('slide.delete', { index }) },
  ]
  const navigate = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (event.altKey || event.nativeEvent.isComposing) return
    const direction = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0
    const last = view.slides.length - 1
    if ((event.ctrlKey || event.metaKey) && direction !== 0) {
      event.preventDefault()
      const target = event.shiftKey ? (direction < 0 ? 0 : last) : Math.max(0, Math.min(last, index + direction))
      const id = view.slides[index]?.id
      if (!readOnly && target !== index && id !== undefined) void run('slide.move', { from: index, to: target }).then((ok) => {
        if (ok) thumbnails.current.get(id)?.focus()
      })
      return
    }
    if (event.ctrlKey || event.metaKey || event.shiftKey) return
    const target = direction ? Math.max(0, Math.min(last, index + direction)) : event.key === 'Home' ? 0 : event.key === 'End' ? last : null
    if (target === null) return
    event.preventDefault()
    if (target === index) return
    const id = view.slides[target]?.id
    if (id !== undefined) void run('slide.go', { index: target }).then((ok) => {
      if (ok) thumbnails.current.get(id)?.focus()
    })
  }
  const clearDrag = () => {
    dragged.current = null
    setMarker(null)
  }
  const handleDrop = (event: DragEvent<HTMLElement>, over: number) => {
    const id = dragged.current
    if (id === null || readOnly) return
    event.preventDefault()
    const from = view.slides.findIndex((slide) => slide.id === id)
    if (from >= 0) {
      const { to } = insertion(event, from, over)
      if (from !== to) void run('slide.move', { from, to })
    }
    clearDrag()
  }
  return (
    <ResizablePane
      as="nav"
      storageKey="slides-rail"
      side="left"
      defaultWidth={DEFAULT_RAIL}
      minWidth={MIN_RAIL}
      maxWidth={MAX_RAIL}
      disabled={narrow}
      aria-label={t('office.deck.slides')}
      data-testid="slide-rail"
      className="w-full border-r border-border bg-sidebar md:w-52"
    >
      <div className="flex h-dense items-center gap-1 border-b border-border px-3">
        <Button compact variant="quiet" className="min-w-0 justify-start gap-1 px-1.5" title={t('office.deck.newSlide')} disabled={readOnly} onClick={() => run('slide.new')}>
          <PlusIcon className="size-4 shrink-0" aria-hidden="true" />
          <span className="truncate">{t('office.deck.newSlide')}</span>
        </Button>
      </div>
      <ol role="list" className="min-h-0 flex-1 list-none space-y-2 overflow-y-auto p-2" onDragLeave={(event) => {
        const to = event.relatedTarget
        if (!(to instanceof Node) || !event.currentTarget.contains(to)) setMarker(null)
      }}>
        {view.slides.map((slide, index) => (
          <li
            key={slide.id}
            data-testid={`slide-item-${index}`}
            data-slide-id={slide.id}
            data-drop-side={marker?.slide === slide.id ? marker.side : undefined}
            className="relative select-none"
            draggable={!readOnly}
            onDragStart={(event) => {
              if (readOnly) return
              dragged.current = slide.id
              event.dataTransfer.effectAllowed = 'move'
              event.dataTransfer.setData('text/plain', String(slide.id))
            }}
            onDragOver={(event) => {
              if (dragged.current === null || readOnly) return
              const from = view.slides.findIndex((candidate) => candidate.id === dragged.current)
              if (from < 0) return
              const { side, to } = insertion(event, from, index)
              event.preventDefault()
              event.dataTransfer.dropEffect = from === to ? 'none' : 'move'
              setMarker((current) => from === to ? null : current?.slide === slide.id && current.side === side ? current : { slide: slide.id, side })
            }}
            onDrop={(event) => handleDrop(event, index)}
            onDragEnd={clearDrag}
          >
            {marker?.slide === slide.id ? <span aria-hidden className={cn('pointer-events-none absolute inset-x-1 z-10 h-0.5 bg-primary', marker.side === 'before' ? '-top-1' : '-bottom-1')} /> : null}
            <ContextMenu entries={entries(index)} onOpen={() => run('slide.go', { index })}>
              <Button
                ref={(element) => {
                  if (element) thumbnails.current.set(slide.id, element)
                  else thumbnails.current.delete(slide.id)
                }}
                variant="quiet"
                data-testid={`slide-thumb-${index}`}
                aria-current={index === view.current}
                tabIndex={index === view.current ? 0 : -1}
                onKeyDown={(event) => navigate(event, index)}
                aria-label={t('office.deck.slideN', { n: index + 1 })}
                className={cn('h-auto! w-full items-start justify-start gap-2 p-1', index === view.current && 'bg-selected')}
                onClick={() => run('slide.go', { index })}
              >
                <span className="w-4 shrink-0 pt-1 text-xs text-muted-foreground">{index + 1}</span>
                <span className={cn('overflow-hidden rounded-sm border bg-background', index === view.current ? 'border-primary' : 'border-border', slide.hidden && 'opacity-50')}>
                  <SlideImage session={session} page={index} scale={scale} slide={view.slideSize} revision={view.revision} />
                </span>
              </Button>
            </ContextMenu>
          </li>
        ))}
      </ol>
    </ResizablePane>
  )
}
