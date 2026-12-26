import { useEffect, useRef, useState } from 'react'
import { later } from '../../ui/timers'

const PAUSE_MS = 2000

export function useTyping() {
  const [field, setField] = useState<Element | null>(null)
  const [isTyping, setTyping] = useState(false)
  const cancel = useRef(() => {})

  useEffect(() => {
    if (!field) return
    const left = () => setField(null)
    field.addEventListener('focusout', left)
    return () => field.removeEventListener('focusout', left)
  }, [field])

  useEffect(() => () => cancel.current(), [])

  const typed = () => {
    setField(document.activeElement === document.body ? null : document.activeElement)
    setTyping(true)
    cancel.current()
    cancel.current = later(() => setTyping(false), PAUSE_MS)
  }

  return { isHere: field !== null, isTyping, typed }
}
