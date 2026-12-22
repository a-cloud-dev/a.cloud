import { describe, expect, test } from 'vitest'
import { stepTo, targetFor, viewerKind, type ViewerItem } from './viewerState'

const items: ViewerItem[] = [1, 2, 3].map((id) => ({ id, name: `f${id}`, mime: 'image/png', size: 1 }))

describe('viewer navigation', () => {
  test('steps stop at both ends', () => {
    expect(stepTo(items, 2, 1)).toBe(3)
    expect(stepTo(items, 3, 1)).toBeNull()
    expect(stepTo(items, 1, -1)).toBeNull()
    expect(stepTo(items, 99, 1)).toBeNull()
  })

  test('keys map to targets', () => {
    expect(targetFor(items, 2, 'ArrowLeft')).toBe(1)
    expect(targetFor(items, 2, 'Home')).toBe(1)
    expect(targetFor(items, 2, 'End')).toBe(3)
    expect(targetFor(items, 2, 'x')).toBeNull()
  })

  test('classifies media types', () => {
    expect(viewerKind({ mime: 'application/pdf', name: 'a' })).toBe('pdf')
    expect(viewerKind({ mime: 'text/markdown', name: 'a' })).toBe('markdown')
    expect(viewerKind({ mime: 'application/octet-stream', name: 'Notes.MD' })).toBe('markdown')
    expect(viewerKind({ mime: 'text/plain', name: 'a.txt' })).toBe('text')
    expect(viewerKind({ mime: 'application/zip', name: 'a' })).toBe('none')
    expect(viewerKind({ mime: 'application/x-tex', name: 'main.tex' })).toBe('text')
  })
})
