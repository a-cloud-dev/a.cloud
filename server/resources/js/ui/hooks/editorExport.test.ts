import { describe, expect, it } from 'vitest'
import { acceptsExport } from './editorExport'

const zip = new Uint8Array([0x50, 0x4b, 3, 4, 8]).buffer
const png = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]).buffer
const download = (name:string, bytes: ArrayBuffer, requestId?:string) => ({ type: 'acloud:design-download' as const, name, bytes, requestId })

describe('Design exports', () => {
  it('allows native copy and PNG, not native copy from a different plugin', () => {
    expect(acceptsExport('design', download('UI Kit.figcraft', zip, 'save-1'))).toBe(true)
    expect(acceptsExport('design', download('Artboard.png', png))).toBe(true)
    expect(acceptsExport('tex', download('UI Kit.figcraft', zip, 'save-1'))).toBe(false)
  })

  it('rejects mislabeled bytes, active files, paths, and unmanaged Figma writeback', () => {
    for (const bad of [download('UI Kit.fig', zip), download('ui.html', png), download('../screen.png', png), download('native.figcraft', png), download('Artboard.png', png, 'save-2')]) {
      expect(acceptsExport('design', bad)).toBe(false)
    }
  })
})
