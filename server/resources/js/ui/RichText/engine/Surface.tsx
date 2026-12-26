import { useLayoutEffect, useRef } from 'react'
import type { TextEngine } from './TextEngine'

export function Surface({ engine, className }: { engine: TextEngine; className?: string }) {
  const element = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => engine.attach(element.current), [engine])
  return <div ref={element} className={className} />
}
