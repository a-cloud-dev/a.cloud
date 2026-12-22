import { act, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'

export function render(node: ReactNode) {
  const host = globalThis.document.createElement('div')
  globalThis.document.body.append(host)
  const root = createRoot(host)
  const show = (next: ReactNode) => act(() => root.render(next))
  show(node)
  return { host, show, unmount: () => act(() => root.unmount()) }
}

export function click(element: Element | null | undefined): void {
  if (!element) throw new Error('nothing to click')
  act(() => {
    element.dispatchEvent(new MouseEvent('click', { bubbles: true }))
  })
}

export function paste(target: Element | null, data: Record<string, string>): void {
  if (!target) throw new Error('nowhere to paste')
  const clipboard = new DataTransfer()
  for (const [type, value] of Object.entries(data)) clipboard.setData(type, value)
  act(() => {
    target.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData: clipboard }))
  })
}
