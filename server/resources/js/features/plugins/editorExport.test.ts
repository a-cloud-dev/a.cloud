import { expect, test } from 'vitest'
import { acceptsExport } from '@/ui/hooks/editorExport'

test('exports are limited to the matching editor and payload', () => {
  const tex = { type: 'acloud:overleaf', text: '\\section{Test}' } as const
  const png = { type: 'acloud:export-png', bytes: new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]).buffer } as const
  expect(acceptsExport('tex', tex)).toBe(true)
  expect(acceptsExport('diagrams', png)).toBe(true)
  expect(acceptsExport('tex', png)).toBe(false)
  expect(acceptsExport('diagrams', tex)).toBe(false)
  expect(acceptsExport('other', tex)).toBe(false)
  expect(acceptsExport('tex', { ...tex, text: '' })).toBe(false)
  expect(acceptsExport('tex', { ...tex, text: 'a'.repeat(2_000_001) })).toBe(false)
  expect(acceptsExport('diagrams', { ...png, bytes: new ArrayBuffer(16) })).toBe(false)
})
