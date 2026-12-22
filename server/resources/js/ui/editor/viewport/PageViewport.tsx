import { useState, useSyncExternalStore, type MouseEvent, type PointerEvent, type RefObject } from 'react'
import type { ScrollBox } from '@/ui/hooks/useScrollBox'
import { useScrollTo } from '@/ui/hooks/useScrollBox'
import { useSubscription } from '@/ui/hooks/useSubscription'
import { devicePixelRatio } from '@/ui/hooks/usePageRaster'
import { SelectionBar } from '../chrome/SelectionBar'
import type { EngineSession } from '../engine/session'
import type { Runner } from '../model/commandModel'
import { InputSurface } from '../input/InputSurface'
import type { InputController } from '../input/inputController'
import type { PointerController } from '../input/pointerController'
import { PX_PER_PT, layoutPages, pointOnPage, scrollToReveal, visibleSlots } from './layout'
import { PageFrame } from './PageFrame'
import type { TilePainter } from './TilePainter'
import type { RemoteMark } from './types'

type Props = {
  session: EngineSession
  scroller: RefObject<HTMLDivElement | null>
  inputRef: RefObject<HTMLTextAreaElement | null>
  box: ScrollBox
  zoom: number
  readOnly: boolean
  label: string
  painter: TilePainter
  input: InputController
  pointer: PointerController
  remotes: readonly RemoteMark[]
  runner: Runner
  apple: boolean
  onPalette: () => void
}

const OVERSCAN_PX = 800

function contentPoint(event: MouseEvent<HTMLElement>) {
  const rect = event.currentTarget.getBoundingClientRect()
  return { x: event.clientX - rect.left, y: event.clientY - rect.top }
}

export function PageViewport({ session, scroller, inputRef, box, zoom, readOnly, label, painter, input, pointer, remotes, runner, apple, onPalette }: Props) {
  const [dragging, setDragging] = useState(false)
  const view = useSyncExternalStore(session.subscribe, session.view)
  const [dismissedSelection, setDismissedSelection] = useState<string | null>(null)
  const selectionKey = view.selection.map(({ page, x, y, w, h }) => [page, x, y, w, h].join(':')).join(';')
  const showSelectionBar = !dragging && runner.adapter.floating?.length && !readOnly && selectionKey !== '' && selectionKey !== dismissedSelection
  const version = useSyncExternalStore(session.subscribe, session.getVersion)
  useSubscription(session.subscribe, () => painter.invalidate(session.view().caret))
  const css = PX_PER_PT * zoom
  const layout = layoutPages(view.pages, css, box.width)
  const slots = visibleSlots(layout, box.top, box.height, OVERSCAN_PX)
  const caretSlot = view.caret ? layout.slots[view.caret.page] : undefined
  const reveal = box.height > 0 && caretSlot && view.caret ? scrollToReveal(caretSlot, css, view.caret, box.top, box.height) : null
  useScrollTo(scroller, reveal, version)
  const at = (event: MouseEvent<HTMLElement>) => {
    const point = contentPoint(event)
    return pointOnPage(layout, css, point.x, point.y)
  }
  const press = (event: MouseEvent<HTMLElement>) => {
    event.preventDefault()
    inputRef.current?.focus({ preventScroll: true })
    if (event.button > 2 || (event.button === 2 && view.selection.length > 0)) return
    const target = at(event)
    if (target) {
      setDragging(true)
      pointer.down(target, { shift: event.shiftKey, detail: Math.max(1, event.detail) })
    }
  }
  const capture = (event: PointerEvent<HTMLElement>) => {
    if (event.pointerType === 'mouse') event.currentTarget.setPointerCapture(event.pointerId)
  }
  const move = (event: PointerEvent<HTMLElement>) => {
    const target = pointer.dragging && event.pointerType === 'mouse' ? at(event) : null
    if (target) pointer.move(target)
  }
  const scale = Math.min(4, css * devicePixelRatio())
  return (
    <div
      data-testid="engine-content"
      className="relative"
      style={{ width: layout.width, height: layout.height }}
      onKeyDownCapture={(event) => {
        if (event.key !== 'Escape' || event.nativeEvent.isComposing || !showSelectionBar) return
        event.preventDefault()
        event.stopPropagation()
        setDismissedSelection(selectionKey)
        inputRef.current?.focus({ preventScroll: true })
      }}
      onMouseDown={(event) => {
        setDismissedSelection(null)
        press(event)
      }}
      onPointerDown={capture}
      onPointerMove={move}
      onPointerUp={() => {
        setDragging(false)
        pointer.up()
      }}
      onPointerCancel={() => {
        setDragging(false)
        pointer.up()
      }}
    >
      {slots.map((slot) => (
        <PageFrame
          key={slot.index}
          slot={slot}
          css={css}
          scale={scale}
          box={box}
          painter={painter}
          caret={view.caret?.page === slot.index ? view.caret : null}
          selection={view.selection.filter((rect) => rect.page === slot.index)}
          remotes={remotes}
          readOnly={readOnly}
        />
      ))}
      {showSelectionBar ? (
        <SelectionBar session={session} runner={runner} apple={apple} selection={view.selection} layout={layout} css={css} />
      ) : null}
      <InputSurface controller={input} label={label} readOnly={readOnly} caret={view.caret} selected={view.selection.length > 0} version={version} left={caretSlot?.left ?? 0} top={caretSlot?.top ?? 0} css={css} onPalette={onPalette} inputRef={inputRef} />
    </div>
  )
}
