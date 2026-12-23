import { useRef, type CSSProperties } from 'react'

type Props = { src: string; title: string; height?: CSSProperties['height']; onOpen: (frame: Window) => void; onLeave: () => void }

export function SurfaceFrame({ src, title, height = 'calc(100dvh - 12rem)', onOpen, onLeave }: Props) {
  const opened = useRef(false)
  return (
    <iframe
      data-slot="surface"
      className="block w-full border-0"
      style={{ height }}
      src={src}
      title={title}
      sandbox="allow-scripts allow-modals"
      allow="fullscreen; clipboard-write"
      referrerPolicy="no-referrer"
      onLoad={(event) => {
        const frame = event.currentTarget.contentWindow
        if (opened.current || !frame) return onLeave()
        opened.current = true
        onOpen(frame)
      }}
    />
  )
}
