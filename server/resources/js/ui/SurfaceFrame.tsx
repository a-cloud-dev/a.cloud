import { useEffect, useRef, useState, type CSSProperties } from 'react'
import { useT } from '@/i18n'
import { LoaderCircleIcon } from 'lucide-react'
import { cn } from './cn'
import { later } from './timers'

const QUIET_MS = 300

type Props = { src: string; title: string; ready: boolean; height?: CSSProperties['height']; onOpen: (frame: Window, element: HTMLIFrameElement) => void; onLeave: () => void; fill?: boolean }

export function SurfaceFrame({ src, title, ready, height = 'calc(100dvh - 12rem)', onOpen, onLeave, fill }: Props) {
  const opened = useRef(false)
  return (
    <div data-slot="surface-box" className={cn('relative flex w-full flex-col', fill && 'min-h-0 grow !shrink')} style={fill ? undefined : { height }}>
      <iframe
        data-slot="surface"
        className={cn('block min-h-0 w-full grow border-0', !ready && 'opacity-0')}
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
      {ready ? null : <Waiting />}
    </div>
  )
}

function Waiting() {
  const t = useT()
  const [late, setLate] = useState(false)
  useEffect(() => later(() => setLate(true), QUIET_MS), [])
  if (!late) return null
  return (
    <div role="status" aria-label={t('common.loading')} className="pointer-events-none absolute inset-0 grid place-items-center text-muted-foreground">
      <LoaderCircleIcon aria-hidden className="size-6 animate-spin motion-reduce:animate-none" />
    </div>
  )
}
