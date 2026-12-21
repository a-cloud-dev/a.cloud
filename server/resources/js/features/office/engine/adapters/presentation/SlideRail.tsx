import { useRef, useState, type KeyboardEvent } from 'react'
import { CopyIcon, EyeOffIcon, PlusIcon, Trash2Icon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { ToolbarButton } from '@/ui/kit'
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

export function SlideRail({ session, readOnly }: AdapterContext) {
  const t = useT()
  const narrow = useIsPhone()
  const railWidth = usePaneWidth('slides-rail', DEFAULT_RAIL, MIN_RAIL, MAX_RAIL)
  const view = useDeckView(session)
  const scale = thumbScale(Math.max(120, (narrow ? DEFAULT_RAIL : railWidth) - CHROME_PX), view.slideSize)
  const thumbnails = useRef(new Map<number, HTMLButtonElement>())
  const [dragFrom, setDragFrom] = useState<number | null>(null)
  const run = (id: string, params: Record<string, unknown> = {}) => runCommand(session, id, params)
  const entries = (index: number): MenuEntry[] => [
    { id: 'new', label: t('office.deck.newSlide'), icon: PlusIcon, disabled: readOnly, onSelect: () => run('slide.new') },
    { id: 'duplicate', label: t('office.deck.duplicateSlide'), icon: CopyIcon, disabled: readOnly, onSelect: () => run('slide.duplicate', { index }) },
    { id: 'hide', label: view.slides[index]?.hidden ? t('office.deck.showSlide') : t('office.deck.hideSlide'), icon: EyeOffIcon, disabled: readOnly, onSelect: () => run('slide.hide', { index }) },
    { kind: 'separator', id: 'sep' },
    { id: 'delete', label: t('office.deck.deleteSlide'), icon: Trash2Icon, danger: true, disabled: readOnly || view.slides.length < 2, onSelect: () => run('slide.delete', { index }) },
  ]
  const navigate = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const last = view.slides.length - 1
    const target = event.key === 'ArrowUp' ? Math.max(0, index - 1)
      : event.key === 'ArrowDown' ? Math.min(last, index + 1)
        : event.key === 'Home' ? 0
          : event.key === 'End' ? last : null
    if (target === null) return
    event.preventDefault()
    if (target === index) return
    void run('slide.go', { index: target }).then((changed) => {
      if (changed) thumbnails.current.get(target)?.focus()
    })
  }
  const drop = (to: number) => {
    if (dragFrom !== null && dragFrom !== to && !readOnly) run('slide.move', { from: dragFrom, to })
    setDragFrom(null)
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
        <ToolbarButton label={t('office.deck.duplicateSlide')} icon={<CopyIcon className="size-4" />} disabled={readOnly} onClick={() => run('slide.duplicate')} />
        <ToolbarButton label={t('office.deck.deleteSlide')} icon={<Trash2Icon className="size-4" />} disabled={readOnly || view.slides.length < 2} onClick={() => run('slide.delete')} />
      </div>
      <ol className="min-h-0 flex-1 list-none space-y-2 overflow-y-auto p-2">
        {view.slides.map((slide, index) => (
          <li key={slide.id} data-testid={`slide-item-${index}`} draggable={!readOnly} onDragStart={() => setDragFrom(index)} onDragOver={(event) => event.preventDefault()} onDrop={() => drop(index)} onDragEnd={() => setDragFrom(null)}>
            <ContextMenu entries={entries(index)} onOpen={() => run('slide.go', { index })}>
              <Button
                ref={(element) => {
                  if (element) thumbnails.current.set(index, element)
                  else thumbnails.current.delete(index)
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
