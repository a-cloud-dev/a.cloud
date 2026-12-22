import { STATUS_COLORS } from '../blocks/context'
import type { References } from './references'

type Test = (value: string) => boolean

const MAX_TEXT = 1_000
const MAX_SIZE_PT = 10_000

const anyText: Test = (value) => value.length <= MAX_TEXT
const among = (...allowed: readonly string[]): Test => (value) => allowed.includes(value)
const userId: Test = (value) => /^\d{1,16}$/.test(value) && Number.isSafeInteger(Number(value))
const size: Test = (value) => /^\d{1,5}(\.\d{1,4})?$/.test(value) && Number(value) > 0 && Number(value) <= MAX_SIZE_PT
const flag = among('true', 'false')

const BY_TAG: Readonly<Record<string, Readonly<Record<string, Test>>>> = {
  DIV: { 'data-page-break': among('true'), 'data-panel': among('info', 'note', 'warning', 'success'), 'data-open': flag, 'data-expand-title': among('true') },
  SPAN: { 'data-user': userId, 'data-status': among('true'), 'data-text': anyText, 'data-color': among(...STATUS_COLORS), 'data-due': (value) => /^(\d{4}-\d{2}-\d{2})?$/.test(value) },
  IMG: { 'data-width': size, 'data-height': size, 'data-wrap': among('inline', 'left', 'right', 'break') },
  A: { 'data-embed': among('file', 'issue'), 'data-name': anyText, 'data-mime': anyText, 'data-key': anyText, 'data-title': anyText, 'data-resolved': flag },
}

export function ownData(element: Element, known: References): [string, string][] {
  const tests = BY_TAG[element.tagName] ?? {}
  if (element.tagName === 'A' && !known.links.has(element.getAttribute('href') ?? '')) return []
  const kept = Object.entries(tests).flatMap(([name, test]): [string, string][] => {
    const value = element.getAttribute(name)
    return value !== null && test(value) ? [[name, value]] : []
  })
  const image = element.tagName === 'IMG' ? element.getAttribute('data-image') : null
  return image !== null && known.images.has(image) ? [...kept, ['data-image', image]] : kept
}
