import { later } from '../timers'

export type TextField = Pick<HTMLTextAreaElement, 'value' | 'selectionStart' | 'selectionEnd'>

export type TextEdit = { value: string; start: number; end: number }

export function wrapped(element: TextField, before: string, after: string, fallback: string): TextEdit {
  const { value, selectionStart, selectionEnd } = element
  const chosen = value.slice(selectionStart, selectionEnd) || fallback
  const next = `${value.slice(0, selectionStart)}${before}${chosen}${after}${value.slice(selectionEnd)}`
  const start = selectionStart + before.length
  return { value: next, start, end: start + chosen.length }
}

export function prefixed(element: TextField, prefix: string): TextEdit {
  const { value, selectionStart, selectionEnd } = element
  const from = value.lastIndexOf('\n', selectionStart - 1) + 1
  const block = value.slice(from, selectionEnd).split('\n').map((line) => `${prefix}${line}`).join('\n')
  return { value: `${value.slice(0, from)}${block}${value.slice(selectionEnd)}`, start: from, end: from + block.length }
}

export function inserted(element: TextField, text: string): TextEdit {
  const { value, selectionStart, selectionEnd } = element
  const end = selectionStart + text.length
  return { value: `${value.slice(0, selectionStart)}${text}${value.slice(selectionEnd)}`, start: end, end }
}

export function restoreSelection(element: HTMLTextAreaElement, start: number, end: number): void {
  later(() => {
    element.focus()
    element.setSelectionRange(start, end)
  }, 0)
}
