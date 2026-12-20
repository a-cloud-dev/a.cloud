import { expect, test } from 'vitest'
import type { PluginEditorView } from '@/types/api'
import { canCreateDesign } from './design'
import { officePath } from './officePath'

const design: PluginEditorView = {
  pluginId: 'design', pluginVersion: '1.0.0', id: 'design', title: 'Design',
  mode: 'engine', entry: 'assets/design-worker.js', iconUrl: null,
  extensions: ['.figcraft'], mimeTypes: [], capabilities: ['view', 'edit', 'acloud-design-engine-v1'],
  access: { state: 'available' },
}

test('Design creation requires its active, writable, available native format', () => {
  expect(canCreateDesign()).toBe(false)
  expect(canCreateDesign([{ ...design, capabilities: ['view', 'edit'] }])).toBe(false)
  expect(canCreateDesign([design])).toBe(true)
  expect(canCreateDesign([{ ...design, mode: 'canvas' }])).toBe(false)
  expect(canCreateDesign([{ ...design, pluginId: 'other' }])).toBe(false)
  expect(canCreateDesign([{ ...design, extensions: ['.fig'] }])).toBe(false)
  expect(canCreateDesign([{ ...design, capabilities: ['view'] }])).toBe(false)
  expect(canCreateDesign([{ ...design, access: { state: 'zoneRestricted', requiredZone: 'vpn', zoneLabel: 'VPN' } }])).toBe(false)
})

test('Drive opens native designs in the plugin but leaves incoming Figma files as originals', () => {
  const editors = [{ ...design, extensions: ['.figcraft', '.fig'], mimeTypes: ['application/octet-stream'] }]
  expect(officePath({ id: 8, name: 'Board.FIGCRAFT', isDir: false }, editors)).toBe('/files/8/edit/design')
  expect(officePath({ id: 9, name: 'Original.fig', mime: 'application/octet-stream', isDir: false }, editors)).toBeNull()
  expect(officePath({ id: 10, name: 'Unrelated.bin', mime: 'application/octet-stream', isDir: false }, editors)).toBeNull()
})


test('an explicit import-only contribution can open a Figma original without enabling New', () => {
  const figmaImport: PluginEditorView = { ...design, id: 'figma-import', extensions: ['.fig'], capabilities: ['view', 'acloud-design-engine-v1'] }
  expect(canCreateDesign([figmaImport])).toBe(false)
  expect(officePath({ id: 8, name: 'Board.FIG', isDir: false }, [design, figmaImport])).toBe('/files/8/edit/design')
  expect(officePath({ id: 9, name: 'Unrelated.json', isDir: false }, [design, figmaImport])).toBeNull()
})
