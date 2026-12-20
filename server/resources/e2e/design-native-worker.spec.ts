import { readFile } from 'node:fs/promises'
import { extname, resolve, sep } from 'node:path'
import { expect, test } from '@playwright/test'
import { signIn } from './helpers'

const DIST = process.env.E2E_DESIGN_ENGINE_DIST
const ASSET = '/plugin-assets/design/1.0.0/assets/'
const entryId = 83
const edit = `/files/${entryId}/edit/design`
const mime = 'application/vnd.figcraft+zip'
const contentTypes: Readonly<Record<string, string>> = { '.js': 'application/javascript', '.wasm': 'application/wasm', '.json': 'application/json' }
const csp = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'"

test('a.cloud native design creates, renames and reopens actual FigCraft WASM layers without an iframe', async ({ page }) => {
  test.skip(!DIST || process.env.E2E_REAL === '1', 'Uses the real design WASM distribution and fixture-backed a.cloud Drive endpoints')
  if (!DIST) return
  const root = resolve(DIST)
  let bytes = await readFile('tests/fixtures/design/blank.figcraft')
  let revision = 'r-first'
  let authoring = false
  const native = {
    file: { id: entryId, name: 'Board.figcraft', isDir: false, size: bytes.length, mime, etag: revision, modifiedAt: 1, createdAt: 1, trashedAt: null, owner: { id: 1, displayName: 'Ada Admin', username: 'admin' }, modifiedBy: null, canEdit: true, canDelete: true, canShare: true, isMount: false, isStarred: false, isShared: false, hasThumbnail: false, place: null },
    parentId: 1, canEdit: true, serverTex: false,
    editor: { pluginId: 'design', pluginVersion: '1.0.0', id: 'design', title: 'Design', mode: 'engine', entry: 'assets/design-worker.js', iconUrl: null, extensions: ['.figcraft'], mimeTypes: [mime], capabilities: ['view', 'edit', 'acloud-design-engine-v1'], access: { state: 'available' } },
  }
  await signIn(page)
  await page.route(`**${edit}`, async (route) => {
    const response = await route.fetch({ url: new URL('/files', route.request().url()).href })
    const html = (await response.text()).replace(/(<script data-page="app" type="application\/json">)(.*?)(<\/script>)/, (_, open, raw, close) => {
      const current = JSON.parse(raw)
      current.component = 'plugins/Editor'
      current.url = edit
      current.props.view = { ...native, editor: { ...native.editor, capabilities: [...native.editor.capabilities, ...(authoring ? ['acloud-design-authoring-v1'] : [])] }, file: { ...native.file, etag: revision, size: bytes.length }, revision }
      return open + JSON.stringify(current) + close
    })
    await route.fulfill({ response, body: html })
  })
  await page.route(`**${ASSET}**`, async (route) => {
    const path = resolve(root, decodeURIComponent(new URL(route.request().url()).pathname.slice(ASSET.length)))
    if (!path.startsWith(root + sep)) return route.abort()
    await route.fulfill({ path, contentType: contentTypes[extname(path)] ?? 'application/octet-stream', headers: { 'content-security-policy': csp } })
  })
  await page.route(`**/files/${entryId}/content`, (route) => route.fulfill({ body: bytes, contentType: mime }))
  await page.route(`**/files/${entryId}/plugin-bytes?*`, (route) => {
    expect(route.request().method()).toBe('PUT')
    expect(new URL(route.request().url()).searchParams.get('revision')).toBe(revision)
    const updated = route.request().postDataBuffer()
    expect(updated?.subarray(0, 4).toString('hex')).toBe('504b0304')
    if (!updated) throw new Error('Design engine did not save bytes')
    bytes = Buffer.from(updated)
    revision = 'r-after-edit'
    return route.fulfill({ json: { ...native.file, etag: revision, size: bytes.length } })
  })
  await page.goto(edit)
  const editor = page.locator('[data-native-design]')
  await expect(editor).toBeVisible({ timeout: 60_000 })
  await expect(page.locator('iframe')).toHaveCount(0)
  await expect(editor.getByRole('button', { name: 'More creation tools' })).toHaveCount(0)
  authoring = true
  await page.reload()
  await expect(editor.getByRole('button', { name: 'More creation tools' })).toBeVisible({ timeout: 60_000 })
  await editor.getByRole('button', { name: 'Add rectangle' }).click()
  const name = editor.getByRole('textbox', { name: 'Layer name' })
  await expect(name).toBeEditable()
  await name.fill('Ship from suite components')
  await name.press('Enter')
  const layer = editor.getByRole('treeitem', { name: /Ship from suite components/ })
  await expect(layer).toBeVisible()
  const canvas = editor.getByRole('region', { name: 'Design canvas' })
  await canvas.focus()
  await page.keyboard.press('h')
  await expect(editor.getByLabel('Hand', { exact: true })).toHaveAttribute('aria-checked', 'true')
  await page.keyboard.press('v')
  await expect(editor.getByLabel('Select', { exact: true })).toHaveAttribute('aria-checked', 'true')
  await page.keyboard.press('Equal')
  await expect(editor.getByLabel('Canvas zoom relative to fit', { exact: true })).toHaveText('125%')
  await page.keyboard.press('0')
  await expect(editor.getByLabel('Canvas zoom relative to fit', { exact: true })).toHaveText('100%')

  await editor.getByRole('button', { name: 'Lock Ship from suite components', exact: true }).click()
  await expect(layer).toHaveAttribute('aria-description', 'Locked layer')
  await expect(name).not.toBeEditable()
  await editor.getByRole('button', { name: 'Unlock Ship from suite components', exact: true }).click()
  await expect(name).toBeEditable()
  await name.fill('Unsaved testing')
  await name.press('Escape')
  await expect(name).toHaveValue('Ship from suite components')

  await editor.getByRole('button', { name: 'More creation tools' }).click()
  await page.getByRole('menuitemcheckbox', { name: /Frame/ }).click()
  const bounds = await canvas.boundingBox()
  if (!bounds) throw new Error('Design canvas has no viewport')
  await page.mouse.move(bounds.x + bounds.width * 0.18, bounds.y + bounds.height * 0.19)
  await page.mouse.down()
  await page.mouse.move(bounds.x + bounds.width * 0.47, bounds.y + bounds.height * 0.42, { steps: 4 })
  await page.mouse.up()
  await expect(editor.getByRole('treeitem', { name: 'Frame', exact: true })).toBeVisible()
  const fill = editor.getByRole('textbox', { name: 'Fill', exact: true })
  await expect(fill).toBeEditable()
  await fill.fill('#e9f2ff')
  await fill.press('Enter')
  await expect(fill).toHaveValue('#E9F2FF')
  const propertyPanel = editor.getByRole('complementary', { name: 'Properties' })
  const panelBox = await propertyPanel.boundingBox()
  if (!panelBox) throw new Error('Inspector is not visible')
  for (const label of ['X position', 'Y position', 'Width', 'Height']) {
    const field = await propertyPanel.getByRole('textbox', { name: label, exact: true }).boundingBox()
    if (!field) throw new Error(`Missing inspector field ${label}`)
    expect(field.x).toBeGreaterThan(panelBox.x + 8)
    expect(field.x + field.width).toBeLessThan(panelBox.x + panelBox.width - 8)
  }

  await canvas.focus()
  await page.keyboard.press('t')
  await canvas.click({ position: { x: bounds.width * 0.54, y: bounds.height * 0.45 } })
  const add = page.getByRole('dialog', { name: 'Add text' })
  const content = add.getByRole('textbox', { name: 'Text content' })
  await expect(content).toBeFocused()
  await content.fill('Headless title')
  await content.press('Control+Enter')
  await expect(add).toBeHidden()
  await expect(canvas).toBeFocused()
  const title = editor.getByRole('treeitem', { name: 'Headless title', exact: true })
  await expect(title).toBeVisible()
  await editor.getByRole('button', { name: 'Edit text', exact: true }).click()
  const modify = page.getByRole('dialog', { name: 'Edit text' })
  await expect(modify.getByRole('textbox', { name: 'Text content' })).toBeFocused()
  await modify.getByRole('textbox', { name: 'Text content' }).fill('Headless title\nEditable subtitle')
  await modify.getByRole('button', { name: 'Apply text' }).click()
  await expect(modify).toBeHidden()
  await expect(editor.getByText('Editable subtitle', { exact: false })).toBeVisible()
  const size = editor.getByRole('textbox', { name: 'Font size', exact: true })
  await size.fill('36')
  await size.press('Enter')
  await expect(size).toHaveValue('36')
  const family = editor.getByRole('textbox', { name: 'Font family', exact: true })
  await family.fill('Figtree')
  await family.press('Enter')
  await expect(family).toHaveValue('Figtree')

  const acknowledged = page.waitForResponse((response) =>
    response.request().method() === 'PUT' && new URL(response.url()).pathname === `/files/${entryId}/plugin-bytes`)
  await canvas.focus()
  await page.keyboard.press('Control+s')
  expect((await acknowledged).ok()).toBe(true)
  expect(revision).toBe('r-after-edit')
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeDisabled()
  await page.reload()
  await expect(page.getByRole('treeitem', { name: /Ship from suite components/ })).toBeVisible({ timeout: 60_000 })
  await expect(page.getByRole('treeitem', { name: 'Frame', exact: true })).toBeVisible()
  await editor.getByRole('treeitem', { name: 'Headless title', exact: true }).click()
  await expect(editor.getByRole('textbox', { name: 'Font size', exact: true })).toHaveValue('36')
  await expect(editor.getByRole('textbox', { name: 'Font family', exact: true })).toHaveValue('Figtree')
  await editor.getByRole('button', { name: 'Edit text', exact: true }).click()
  await expect(page.getByRole('dialog', { name: 'Edit text' }).getByRole('textbox', { name: 'Text content' })).toHaveValue('Headless title\nEditable subtitle')
  await page.getByRole('dialog', { name: 'Edit text' }).getByRole('button', { name: 'Cancel' }).click()
  await expect(editor.getByRole('button', { name: 'Edit text', exact: true })).toBeFocused()
  await expect(canvas.locator('image')).toHaveAttribute('href', /^blob:/)
  if (process.env.E2E_DESIGN_AUTHORING_SCREENSHOT) await page.screenshot({ path: process.env.E2E_DESIGN_AUTHORING_SCREENSHOT })
  await page.setViewportSize({ width: 390, height: 844 })
  const layersTrigger = editor.getByRole('button', { name: 'Layers', exact: true })
  await layersTrigger.click()
  const layers = page.getByRole('dialog', { name: 'Layers' })
  await layers.getByRole('treeitem', { name: 'Ship from suite components', exact: true }).click()
  await expect(layers).toBeHidden()
  await expect(layersTrigger).toBeFocused()
  const propertiesTrigger = editor.getByRole('button', { name: 'Properties', exact: true })
  await propertiesTrigger.click()
  const inspector = page.getByRole('dialog', { name: 'Properties' })
  await expect(inspector.getByRole('textbox', { name: 'Layer name' })).toHaveValue('Ship from suite components')
  await inspector.getByRole('button', { name: 'Close panel', exact: true }).click()
  await expect(inspector).toBeHidden()
  await expect(propertiesTrigger).toBeFocused()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
  await page.setViewportSize({ width: 320, height: 720 })
  await expect(editor.getByRole('button', { name: 'More creation tools' })).toBeVisible()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320)

  if (process.env.E2E_DESIGN_SCREENSHOT) {
    await page.screenshot({ path: process.env.E2E_DESIGN_SCREENSHOT })
  }

})
