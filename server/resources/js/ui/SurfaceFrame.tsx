import { useRef, type CSSProperties } from 'react'
import { cn } from './cn'

type Props = { src: string; title: string; height?: CSSProperties['height']; onOpen: (frame: Window, element: HTMLIFrameElement) => void; onLeave: () => void; fill?: boolean }

export function SurfaceFrame({ src, title, height = 'calc(100dvh - 12rem)', onOpen, onLeave, fill }: Props) {
  const opened = useRef(false)
  return (
    <iframe
      data-slot="surface"
      className={cn('block w-full border-0', fill && 'min-h-0 grow !shrink')}
      style={fill ? undefined : { height }}
      src={src}
      title={title}
      sandbox="allow-scripts allow-modals allow-forms"
      allow="fullscreen; clipboard-write"
      referrerPolicy="no-referrer"
      onLoad={(event) => {
        const frame = event.currentTarget.contentWindow
        if (opened.current || !frame) return onLeave()
        opened.current = true
        onOpen(frame, event.currentTarget)
      }}
    />
  )
}
