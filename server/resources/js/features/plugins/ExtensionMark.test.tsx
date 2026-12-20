import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'
import { renderWithTheme } from '@/ui/iconAudit'
import { ExtensionMark, extensionMarkUrl } from './ExtensionMark'

test('official App Store marks match the 13 public catalog assets', () => {
  const catalogRoot = new URL('../../../../../site/catalog/', import.meta.url)
  const data = JSON.parse(readFileSync(new URL('data.json', catalogRoot), 'utf8'))
  expect(data.extensions).toHaveLength(13)
  for (const { id, icon } of data.extensions) {
    expect(extensionMarkUrl({ id, registryId: 'official', iconUrl: null })).toBeTruthy()
    const preview = new URL(`./extension-marks/${id}.svg`, import.meta.url)
    expect(readFileSync(preview, 'utf8')).toBe(readFileSync(new URL(icon, catalogRoot), 'utf8'))
  }
})

test('custom registries and local uploads keep publisher artwork, even with a matching ID', () => {
  const item = { id: 'forms', iconUrl: '/plugin-assets/forms/custom.svg' }
  expect(extensionMarkUrl({ ...item, registryId: 'custom' })).toBe(item.iconUrl)
  expect(extensionMarkUrl({ ...item, registryId: null })).toBe(item.iconUrl)
  expect(extensionMarkUrl({ ...item, registryId: 'official' })).not.toBe(item.iconUrl)
  expect(extensionMarkUrl({ ...item, id: 'design', registryId: 'official' })).toBe(item.iconUrl)
  expect(extensionMarkUrl({ id: 'unknown', iconUrl: null, registryId: 'official' })).toBeNull()
})

test('a decorative App Store mark renders without an extra accessible name', () => {
  const html = renderWithTheme(<ExtensionMark item={{ id: 'forms', iconUrl: null, registryId: 'official' }} size={24} />)
  expect(html).toContain('alt=""')
  expect(html).toContain('width="24" height="24"')
})
