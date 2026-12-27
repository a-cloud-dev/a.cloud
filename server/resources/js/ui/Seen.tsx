import { useRef, type ReactNode } from 'react'
import { useSeen } from './hooks/useSeen'

export function Seen({ onSeen, children }: { onSeen: () => void; children?: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null)
  useSeen(ref, onSeen)
  return (
    <div ref={ref} className="flex min-h-px min-w-0 flex-col gap-4">
      {children}
    </div>
  )
}
