import type { KeyboardEvent } from 'react'
import { amongAll } from '../keys'

export function tabKeys(event: KeyboardEvent<HTMLDivElement>): void {
  const tabs = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="tab"]')]
  const next = amongAll(tabs, tabs.findIndex((tab) => tab === event.target), event.key)
  if (!next) return
  event.preventDefault()
  next.focus()
  next.click()
}
