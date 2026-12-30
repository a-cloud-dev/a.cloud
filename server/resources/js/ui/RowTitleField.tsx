import { useState, type FocusEvent, type KeyboardEvent, type RefObject } from 'react'
import { flushSync } from 'react-dom'
import { InlineInput } from './kit/InlineInput'

const caretAtEnd = ({ target }: FocusEvent<HTMLElement>) => {
  if (target instanceof HTMLInputElement) target.setSelectionRange(target.value.length, target.value.length)
}

export function useRowTitle(row: RefObject<HTMLElement | null>, title: string, rename: ((title: string) => void) | undefined) {
  const [isTyping, setTyping] = useState(false)
  const finish = (text: string) => {
    setTyping(false)
    const typed = text.trim()
    if (typed !== '' && typed !== title) rename?.(typed)
  }
  const press = (event: KeyboardEvent<HTMLElement>) => {
    if (!(event.target instanceof HTMLInputElement) || (event.key !== 'Enter' && event.key !== 'Escape') || event.nativeEvent.isComposing) return
    event.preventDefault()
    event.stopPropagation()
    const text = event.key === 'Enter' ? event.target.value : title
    flushSync(() => finish(text))
    row.current?.querySelector<HTMLElement>('[data-row-stop]')?.focus()
  }
  const leave = (event: FocusEvent<HTMLElement>) => {
    if (isTyping && event.target.isConnected && event.target instanceof HTMLInputElement) finish(event.target.value)
  }
  const field = isTyping ? <InlineInput autoFocus variant="plain" width="100%" className="-ml-2.25 text-sm font-normal pointer-coarse:text-base" label={title} defaultValue={title} onFocus={caretAtEnd} onKeyDown={press} onBlur={leave} /> : undefined
  return { field, start: rename ? () => setTyping(true) : undefined }
}
