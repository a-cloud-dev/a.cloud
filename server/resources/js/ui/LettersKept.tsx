import { useLayoutEffect, useRef } from 'react'
import { useStore } from '@/store'
import { sought } from './typedAhead'

export function LettersKept({ label, onClose }: { label: string; onClose: () => void }) {
  const input = useRef<HTMLInputElement>(null)
  const text = useStore(sought)
  useLayoutEffect(() => {
    const opener = document.activeElement
    input.current?.focus()
    return () => {
      if (opener instanceof HTMLElement) opener.focus()
    }
  }, [])
  return (
    <input
      ref={input}
      className="sr-only"
      aria-label={label}
      aria-busy
      value={text}
      onChange={(event) => sought.set(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === 'Escape') onClose()
      }}
    />
  )
}
