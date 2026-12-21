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

test('PDF export requires the TeX editor and a bounded PDF payload', () => {
  const pdf = { type: 'acloud:export-pdf', bytes: new Uint8Array([37, 80, 68, 70, 45, 49, 46, 55]).buffer } as const
  expect(acceptsExport('tex', pdf)).toBe(true)
  expect(acceptsExport('diagrams', pdf)).toBe(false)
  expect(acceptsExport('tex', { ...pdf, bytes: new ArrayBuffer(16) })).toBe(false)
  const oversized = new Uint8Array(16_777_217)
  oversized.set(new Uint8Array(pdf.bytes))
  expect(acceptsExport('tex', { ...pdf, bytes: oversized.buffer })).toBe(false)
})

test('new editors declare their own compatible export formats', () => {
  const request = { type: 'acloud:export-pdf', bytes: new Uint8Array([37, 80, 68, 70, 45]).buffer } as const
  expect(acceptsExport('research', request, ['export:pdf'])).toBe(true)
  expect(acceptsExport('research', request, ['export:png'])).toBe(false)
})
