import { useEffect, useEffectEvent, useRef, type ReactNode } from 'react'

const AHEAD = '200px'

export function Seen({ onSeen, children }: { onSeen: () => void; children?: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null)
  const seen = useEffectEvent(onSeen)
  useEffect(() => {
    const element = ref.current
    if (!element) return
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return
        observer.disconnect()
        seen()
      },
      { rootMargin: AHEAD },
    )
    observer.observe(element)
    return () => observer.disconnect()
  }, [])
  return (
    <div ref={ref} className="flex min-h-px min-w-0 flex-col gap-4">
      {children}
    </div>
  )
}
