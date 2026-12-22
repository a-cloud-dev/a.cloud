import { useReducer, type KeyboardEvent, type PointerEvent } from 'react'
import { Button } from './Button'
import { cn } from './cn'
import { MAX_ZOOM, clampOffset, coverScale } from './crop/crop'
import { cropPicture, type Picture } from './crop/picture'
import { Dialog, DialogActions } from './Dialog'
import { usePicture } from './hooks/usePicture'
import { Slider } from './Slider'

export type ImageCropperLabels = { title: string; move: string; zoom: string; cancel: string; apply: string }

export type ImageCropperProps = {
  picture: Blob | null
  shape?: 'circle' | 'square'
  size?: number
  labels: ImageCropperLabels
  onCancel: () => void
  onDone: (dataUrl: string) => void
  onFailed: () => void
}

const FRAME = 280
const KEY_STEP = 10
const ARROWS: Partial<Record<string, { x: number; y: number }>> = { ArrowLeft: { x: -KEY_STEP, y: 0 }, ArrowRight: { x: KEY_STEP, y: 0 }, ArrowUp: { x: 0, y: -KEY_STEP }, ArrowDown: { x: 0, y: KEY_STEP } }

type State = { zoom: number; x: number; y: number; drag: { px: number; py: number; x: number; y: number } | null; busy: boolean }
type Action = { type: 'zoom'; zoom: number } | { type: 'down'; px: number; py: number } | { type: 'move'; px: number; py: number } | { type: 'nudge'; x: number; y: number } | { type: 'up' } | { type: 'busy'; busy: boolean }

function reducerFor(width: number, height: number) {
  return (state: State, action: Action): State => {
    const fit = (zoom: number, x: number, y: number) => ({ zoom, ...clampOffset({ width, height, frame: FRAME, zoom, x, y }) })
    switch (action.type) {
      case 'zoom':
        return { ...state, ...fit(action.zoom, state.x, state.y) }
      case 'down':
        return { ...state, drag: { px: action.px, py: action.py, x: state.x, y: state.y } }
      case 'move':
        return state.drag ? { ...state, ...fit(state.zoom, state.drag.x + action.px - state.drag.px, state.drag.y + action.py - state.drag.py) } : state
      case 'nudge':
        return { ...state, ...fit(state.zoom, state.x + action.x, state.y + action.y) }
      case 'up':
        return { ...state, drag: null }
      case 'busy':
        return { ...state, busy: action.busy }
    }
  }
}

export function ImageCropper(props: ImageCropperProps) {
  const picture = usePicture(props.picture, props.onFailed)
  return picture ? <CropDialog key={picture.url} {...props} opened={picture} /> : null
}

export function CropDialog(props: ImageCropperProps & { opened: Picture }) {
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : props.onCancel())} title={props.labels.title} width={380}>
      <CropArea {...props} />
    </Dialog>
  )
}

export function CropArea({ opened, shape = 'circle', size = 512, labels, onCancel, onDone, onFailed }: ImageCropperProps & { opened: Picture }) {
  const [state, dispatch] = useReducer(reducerFor(opened.width, opened.height), { zoom: 1, x: 0, y: 0, drag: null, busy: false })
  const scale = coverScale(opened.width, opened.height, FRAME) * state.zoom
  const apply = async () => {
    dispatch({ type: 'busy', busy: true })
    try {
      onDone(await cropPicture(opened.source, { frame: FRAME, zoom: state.zoom, x: state.x, y: state.y }, size))
    } catch {
      onFailed()
      dispatch({ type: 'busy', busy: false })
    }
  }
  const pointer = (event: PointerEvent<HTMLElement>) => ({ px: event.clientX, py: event.clientY })
  const nudge = (event: KeyboardEvent<HTMLElement>) => {
    const step = ARROWS[event.key]
    if (!step) return
    event.preventDefault()
    dispatch({ type: 'nudge', ...step })
  }
  return (
    <>
      <div className="flex flex-col-reverse">
        <div className="px-2 pt-3">
          <Slider min={1} max={MAX_ZOOM} step={0.01} value={state.zoom} onChange={(zoom) => dispatch({ type: 'zoom', zoom })} label={labels.zoom} />
        </div>
        <div
          role="group"
          tabIndex={0}
          aria-label={labels.move}
          onKeyDown={nudge}
          onPointerDown={(event) => {
            event.currentTarget.setPointerCapture(event.pointerId)
            dispatch({ type: 'down', ...pointer(event) })
          }}
          onPointerMove={(event) => dispatch({ type: 'move', ...pointer(event) })}
          onPointerUp={() => dispatch({ type: 'up' })}
          onPointerCancel={() => dispatch({ type: 'up' })}
          className={cn('relative mx-auto touch-none overflow-hidden bg-muted outline-none select-none focus-visible:ring-2 focus-visible:ring-ring/60', shape === 'circle' ? 'rounded-full' : 'rounded-md', state.drag ? 'cursor-grabbing' : 'cursor-grab')}
          style={{ width: FRAME, height: FRAME }}
        >
          <img
            src={opened.url}
            alt=""
            draggable={false}
            className="pointer-events-none absolute top-1/2 left-1/2 max-w-none"
            style={{ width: opened.width * scale, height: opened.height * scale, transform: `translate(calc(-50% + ${state.x}px), calc(-50% + ${state.y}px))` }}
          />
        </div>
      </div>
      <DialogActions>
        <Button variant="outlined" onClick={onCancel}>{labels.cancel}</Button>
        <Button variant="filled" disabled={state.busy} onClick={() => void apply()}>{labels.apply}</Button>
      </DialogActions>
    </>
  )
}
