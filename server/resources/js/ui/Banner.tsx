import { useRef, useState, type PointerEvent } from 'react'
import { ImagePlusIcon, MoveVerticalIcon, Trash2Icon } from 'lucide-react'
import { Button, IconButton } from './Button'
import { cn } from './shadcn/utils'

export type BannerTexts = { choose: string; move: string; remove: string; save: string; cancel: string; handle: string }

type Props = {
  colour?: string
  src?: string
  alt?: string
  position?: number
  texts?: BannerTexts
  busy?: number
  onChoose?: (file: File) => void
  onMove?: (position: number) => void
  onRemove?: () => void
}

const MIDDLE = 50
const STEP = 5

const within = (value: number) => Math.round(Math.min(100, Math.max(0, value)))

export function Banner({ colour, src, alt = '', position = MIDDLE, texts, busy, onChoose, onMove, onRemove }: Props) {
  const input = useRef<HTMLInputElement>(null)
  const from = useRef<{ y: number; at: number } | null>(null)
  const [moving, setMoving] = useState<number | null>(null)
  if (colour === undefined && src === undefined && !onChoose) return null
  const empty = colour === undefined && src === undefined
  const shown = moving ?? position
  const drag = (event: PointerEvent<HTMLElement>) => {
    const start = from.current
    if (!start) return
    setMoving(within(start.at - ((event.clientY - start.y) / event.currentTarget.clientHeight) * 100))
  }
  const finish = () => {
    if (moving !== null && moving !== position) onMove?.(moving)
    setMoving(null)
  }
  return (
    <div data-slot="banner" className={cn('group/banner relative w-full shrink-0 overflow-hidden rounded-md', empty ? 'flex justify-end' : 'h-28 md:h-40')} style={{ backgroundColor: colour }}>
      {src === undefined ? (
        alt === '' || empty ? null : <span role="img" aria-label={alt} className="block size-full" />
      ) : (
        <img src={src} alt={alt} draggable={false} className="size-full object-cover" style={{ objectPosition: `center ${shown}%` }} />
      )}
      {moving !== null && texts ? (
        <div
          role="slider"
          tabIndex={0}
          autoFocus
          aria-label={texts.handle}
          aria-orientation="vertical"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={moving}
          className="absolute inset-0 cursor-ns-resize touch-none focus-visible:-outline-offset-2"
          onPointerDown={(event) => {
            event.currentTarget.setPointerCapture(event.pointerId)
            from.current = { y: event.clientY, at: moving }
          }}
          onPointerMove={drag}
          onPointerUp={() => (from.current = null)}
          onKeyDown={(event) => {
            const step = event.key === 'ArrowUp' ? -STEP : event.key === 'ArrowDown' ? STEP : null
            if (step !== null) {
              event.preventDefault()
              setMoving(within(moving + step))
            } else if (event.key === 'Enter') finish()
            else if (event.key === 'Escape') setMoving(null)
          }}
        />
      ) : null}
      {texts && (onChoose || onMove || onRemove) ? (
        <div className={cn('flex items-center gap-1', !empty && 'absolute right-2 bottom-2 rounded-md border border-border bg-background p-0.5 shadow-sm', !empty && moving === null && 'can-hover:opacity-0 can-hover:group-focus-within/banner:opacity-100 can-hover:group-hover/banner:opacity-100')}>
          {moving !== null ? (
            <>
              <Button compact variant="text" type="button" onClick={() => setMoving(null)}>{texts.cancel}</Button>
              <Button compact variant="filled" type="button" onClick={finish}>{texts.save}</Button>
            </>
          ) : (
            <>
              {onChoose ? <Button compact variant="text" type="button" icon={ImagePlusIcon} disabled={busy !== undefined} onClick={() => input.current?.click()}>{busy === undefined ? texts.choose : `${busy}%`}</Button> : null}
              {onMove && src !== undefined ? <IconButton small icon={MoveVerticalIcon} label={texts.move} onClick={() => setMoving(position)} /> : null}
              {onRemove && !empty ? <IconButton small icon={Trash2Icon} label={texts.remove} onClick={onRemove} /> : null}
            </>
          )}
        </div>
      ) : null}
      {onChoose ? (
        <input
          ref={input}
          type="file"
          hidden
          tabIndex={-1}
          accept="image/*"
          onChange={(event) => {
            const [file] = [...(event.target.files ?? [])]
            event.target.value = ''
            if (file) onChoose(file)
          }}
        />
      ) : null}
    </div>
  )
}
