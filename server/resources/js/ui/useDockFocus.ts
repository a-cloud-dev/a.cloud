import { useEffect, useEffectEvent, useLayoutEffect, useRef, type FocusEvent, type RefObject } from 'react'
import { useCreated } from './hooks/useCreated'

const FIELD = 'input:not([type="hidden"]):not(:disabled), textarea:not(:disabled), select:not(:disabled), [contenteditable="true"]'

type Parts = { frame: RefObject<HTMLElement | null>; body: RefObject<HTMLElement | null>; title: RefObject<HTMLElement | null> }

const lost = () => document.activeElement === null || document.activeElement === document.body

export function useDockFocus({ frame, body, title }: Parts, small: boolean, takes: boolean): (event: FocusEvent<HTMLElement>) => void {
  const opener = useCreated(() => (takes && document.activeElement instanceof HTMLElement ? document.activeElement : null))
  const last = useRef<HTMLElement | null>(null)
  const wasSmall = useRef(small)
  const inside = () => frame.current?.contains(document.activeElement) === true
  const content = () => (last.current?.isConnected ? last.current : (body.current?.querySelector<HTMLElement>(FIELD) ?? frame.current))

  const enter = useEffectEvent(() => {
    if (takes && !small && !inside()) content()?.focus()
  })
  const leave = useEffectEvent((node: HTMLElement | null) => {
    if (opener?.isConnected && (node?.contains(document.activeElement) || lost())) opener.focus()
  })
  const resized = useEffectEvent(() => {
    if (wasSmall.current === small) return
    wasSmall.current = small
    if (!inside() && !lost()) return
    if (small) title.current?.focus()
    else content()?.focus()
  })

  useEffect(() => enter(), [])
  useLayoutEffect(() => {
    const node = frame.current
    return () => leave(node)
  }, [frame])
  useEffect(() => resized(), [small])

  return (event) => {
    if (event.target instanceof HTMLElement) last.current = event.target
  }
}
