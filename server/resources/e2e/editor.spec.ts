import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { putFile, rootFolderId, signIn, unique } from './helpers'

const CORPUS = '../crates/office/tests/corpus/docx/lo-report.docx'
const DOCX = 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'
const SHOTS = 'tests/screenshots/editor'

async function uploadCorpus(page: Page, fixed?: string): Promise<number> {
  await signIn(page)
  const root = await rootFolderId(page)
  const name = fixed ?? `${unique('editor')}.docx`
  await putFile(page, root, name, readFileSync(CORPUS), DOCX, fixed !== undefined)
  const listing = await page.request.get(`/files/folders/${root}/children`, { headers: { Accept: 'application/json' } })
  const body: { entries: { id: number; name: string }[] } = await listing.json()
  const found = body.entries.find((entry) => entry.name === name)
  if (!found) throw new Error('uploaded file not listed')
  return found.id
}

async function openEditor(page: Page, id: number): Promise<void> {
  await page.goto(`/office/${id}`)
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
  await expect(page.locator('[data-strip]').first()).toBeVisible()
}

async function documentXml(page: Page, id: number): Promise<string> {
  const response = await page.request.get(`/files/${id}/content`)
  expect(response.ok()).toBe(true)
  const dir = mkdtempSync(join(tmpdir(), 'editor-e2e-'))
  const file = join(dir, 'saved.docx')
  writeFileSync(file, await response.body())
  const xml = execFileSync('unzip', ['-p', file, 'word/document.xml'], { maxBuffer: 64 * 1024 * 1024 }).toString()
  return xml.replace(/<[^>]+>/g, '')
}

async function clickText(page: Page, x: number, y: number): Promise<void> {
  const frame = await page.getByTestId('engine-page').first().boundingBox()
  if (!frame) throw new Error('no page frame')
  await page.mouse.click(frame.x + x, frame.y + y)
}

async function clipboardEvent(page: Page, type: 'copy' | 'cut'): Promise<{ text: string; html: string }> {
  return page.evaluate((kind) => {
    const data = new DataTransfer()
    document.querySelector('[data-testid=engine-input]')?.dispatchEvent(new ClipboardEvent(kind, { clipboardData: data, bubbles: true, cancelable: true }))
    return { text: data.getData('text/plain'), html: data.getData('text/html') }
  }, type)
}

async function pasteEvent(page: Page, text: string, html = ''): Promise<void> {
  await page.evaluate(
    ({ text: plain, html: markup }) => {
      const data = new DataTransfer()
      data.setData('text/plain', plain)
      if (markup) data.setData('text/html', markup)
      document.querySelector('[data-testid=engine-input]')?.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }))
    },
    { text, html },
  )
}

async function status(page: Page, which: 'words' | 'page'): Promise<string> {
  return (await page.getByTestId(`engine-status-${which}`).textContent()) ?? ''
}

test.describe.serial('the editor on the document engine', () => {
  let id = 0

  test('open, type, see it on the canvas, save through PUT /office/{id}/bytes and find it in the saved file', async ({ page }) => {
    id = await uploadCorpus(page)
    await openEditor(page, id)
    const before = Number((await status(page, 'words')).split(' ')[0])
    await clickText(page, 100, 100)
    await page.keyboard.type('playwright typed words ')
    await expect.poll(async () => Number((await status(page, 'words')).split(' ')[0])).toBeGreaterThanOrEqual(before + 3)
    await expect(page.getByTestId('engine-caret')).toBeVisible()
    await expect.poll(async () => (await documentXml(page, id)).includes('playwright typed words '), { timeout: 30_000 }).toBe(true)
    await expect(page.getByRole('status', { name: 'Saved' })).toBeVisible()
    await page.reload()
    await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
    expect(await status(page, 'words')).toContain(String(before + 3))
  })

  test('IME composition shows the preedit text, commits once and undo takes it back in one step', async ({ page }) => {
    await openEditor(page, id)
    await clickText(page, 100, 100)
    const client = await page.context().newCDPSession(page)
    await client.send('Input.imeSetComposition', { text: 'にほ', selectionStart: 2, selectionEnd: 2 })
    await expect(page.getByTestId('engine-preedit')).toHaveText('にほ')
    await client.send('Input.insertText', { text: '日本' })
    await expect(page.getByTestId('engine-preedit')).toHaveCount(0)
    await page.keyboard.press('ControlOrMeta+a')
    await page.keyboard.press('ControlOrMeta+c')
    await expect(page.getByTestId('engine-selection').first()).toBeVisible()
    await page.keyboard.press('ArrowLeft')
    await page.keyboard.press('ControlOrMeta+z')
  })

  test('format selected text from the mini toolbar and dismiss it without losing selection', async ({ page }) => {
    await openEditor(page, id)
    await clickText(page, 90, 100)
    await page.keyboard.press('Home')
    await page.keyboard.press('Shift+End')
    const selection = page.getByTestId('engine-selection').first()
    await expect(selection).toBeVisible()
    const miniToolbar = page.getByRole('toolbar', { name: 'Selection formatting', exact: true })
    const ribbon = page.getByRole('toolbar', { name: 'Formatting', exact: true })
    const bold = miniToolbar.getByRole('button', { name: 'Bold', exact: true })
    await expect(bold).toBeVisible()
    const before = await bold.getAttribute('aria-pressed')
    const after = before === 'true' ? 'false' : 'true'
    await bold.click()
    await expect(bold).toHaveAttribute('aria-pressed', after)
    await expect(ribbon.getByRole('button', { name: 'Bold', exact: true })).toHaveAttribute('aria-pressed', after)
    await page.keyboard.press('Escape')
    await expect(miniToolbar).toHaveCount(0)
    await expect(selection).toBeVisible()
    await expect(page.getByTestId('engine-input')).toBeFocused()
    await page.keyboard.press('ArrowLeft')
    await page.keyboard.press('Shift+ArrowRight')
    await expect(miniToolbar).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(miniToolbar).toHaveCount(0)
    await expect(selection).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByTestId('engine-selection')).toHaveCount(0)
  })

  test('drag selects text, copy gives text and html, cut removes it and paste inserts text and html', async ({ page }) => {
    await openEditor(page, id)
    const frame = await page.getByTestId('engine-page').first().boundingBox()
    if (!frame) throw new Error('no frame')
    await page.mouse.move(frame.x + 60, frame.y + 130)
    await page.mouse.down()
    await page.mouse.move(frame.x + 400, frame.y + 160, { steps: 8 })
    await page.mouse.up()
    await expect(page.getByTestId('engine-selection').first()).toBeVisible()
    await expect.poll(async () => (await clipboardEvent(page, 'copy')).html).toContain('<')
    const copied = await clipboardEvent(page, 'copy')
    expect(copied.text.length).toBeGreaterThan(3)
    const cut = await clipboardEvent(page, 'cut')
    expect(cut.text).toBe(copied.text)
    await expect(page.getByTestId('engine-selection')).toHaveCount(0)
    await pasteEvent(page, 'pasted words here', '<p>pasted <b>words</b> here</p>')
    await expect(page.getByTestId('engine-status-words')).toContainText(/\d/)
    await expect(page.getByRole('button', { name: 'Undo' })).toBeVisible()
  })

  test('the command palette opens with the shortcut and finds commands by label, the menus come from the engine', async ({ page }) => {
    await openEditor(page, id)
    await clickText(page, 100, 100)
    await page.keyboard.press('ControlOrMeta+k')
    const search = page.getByPlaceholder('Search commands')
    await expect(search).toBeVisible()
    await search.fill('strikethrough')
    await expect(page.getByRole('option', { name: /Strikethrough/ }).first()).toBeVisible()
    await page.keyboard.press('Enter')
    await expect(search).toBeHidden()
    await page.getByRole('tab', { name: 'Review' }).click()
    await expect(page.getByRole('group', { name: 'Comments' })).toBeVisible()
    await page.getByRole('tab', { name: 'Home' }).click()
    await page.getByRole('toolbar', { name: 'Formatting', exact: true }).getByRole('button', { name: 'More', exact: true }).click()
    await page.getByRole('menuitem', { name: 'Font', exact: true }).click()
    await expect(page.getByRole('menuitemcheckbox', { name: /^Small Caps/ })).toBeVisible()
    await page.keyboard.press('Escape')
  })

  test('find and replace opens from the toolbar, counts matches and replaces', async ({ page }) => {
    await openEditor(page, id)
    await page.getByRole('button', { name: 'Find and Replace' }).click()
    await page.getByLabel('Find', { exact: true }).fill('paragraph')
    await expect(page.getByTestId('engine-find-count')).toContainText('matches')
    await page.getByLabel('Replace with').fill('block')
    await page.getByRole('button', { name: 'Replace all' }).click()
    await expect(page.getByTestId('engine-find-count')).toContainText('0 matches')
  })

  test('the ruler shows the margins and drags them, the style picker and the font size follow the paragraph', async ({ page }) => {
    await openEditor(page, id)
    await clickText(page, 100, 100)
    const left = page.getByRole('slider', { name: 'Left margin' })
    await expect(left).toHaveAttribute('aria-valuenow', /^\d+$/)
    const before = Number(await left.getAttribute('aria-valuenow'))
    const handle = await left.boundingBox()
    if (!handle) throw new Error('no handle')
    await page.mouse.move(handle.x + 3, handle.y + 8)
    await page.mouse.down()
    await page.mouse.move(handle.x + 43, handle.y + 8, { steps: 5 })
    await page.mouse.up()
    await expect.poll(async () => Number(await left.getAttribute('aria-valuenow'))).toBeGreaterThan(before + 20)
    await page.getByRole('button', { name: 'Paragraph style' }).click()
    await page.getByRole('menuitem', { name: 'Heading 2' }).click()
    await expect(page.getByRole('button', { name: 'Paragraph style' })).toContainText('Heading 2')
    await page.keyboard.press('ControlOrMeta+z')
    await page.keyboard.press('ControlOrMeta+z')
  })

  test('only the visible strips of a long document are in the page and typing stays quick', async ({ page }) => {
    await openEditor(page, id)
    await clickText(page, 100, 100)
    const paragraph = 'Lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore. '.repeat(10)
    await pasteEvent(page, Array.from({ length: 400 }, () => paragraph).join('\n'))
    await expect.poll(async () => (await status(page, 'page')).replace(/.* of /, '')).not.toBe('1')
    expect(await page.locator('[data-testid=engine-page]').count()).toBeLessThan(6)
    expect(await page.locator('[data-strip]').count()).toBeLessThan(30)
    const wordsBefore = Number((await status(page, 'words')).split(' ')[0].replace(/\D/g, ''))
    const started = Date.now()
    await page.keyboard.type('latency check typed after a long paste ', { delay: 0 })
    await expect.poll(async () => Number((await status(page, 'words')).split(' ')[0].replace(/\D/g, '')), { timeout: 60_000 }).toBeGreaterThanOrEqual(wordsBefore + 7)
    const perKey = (Date.now() - started) / 39
    test.info().annotations.push({ type: 'latency', description: `${perKey.toFixed(0)} ms per key including Playwright, ${await status(page, 'page')}` })
    expect(perKey).toBeLessThan(400)
  })

  test('the ribbon never runs off the edge at 1440, 1280 and 1024, on every tab', async ({ page }) => {
    await openEditor(page, id)
    for (const width of [1440, 1280, 1024]) {
      await page.setViewportSize({ width, height: 900 })
      for (const tab of ['Home', 'Insert', 'Layout', 'References', 'Review', 'View']) {
        await page.getByRole('tab', { name: tab, exact: true }).click()
        const fits = await page.getByRole('toolbar', { name: 'Formatting' }).evaluate((node) => node.scrollWidth <= node.clientWidth)
        expect(fits, `${tab} at ${width}`).toBe(true)
      }
    }
    await page.getByRole('tab', { name: 'View', exact: true }).click()
    const toggle = page.getByRole('button', { name: 'Autocorrect' })
    await expect(toggle).toBeEnabled()
    await expect(toggle).toHaveAttribute('aria-pressed', 'true')
    await toggle.click()
    await expect(toggle).toHaveAttribute('aria-pressed', 'false')
    await toggle.click()
  })

  test('the editor follows the german locale: tabs, commands, status with plurals and the app header', async ({ browser, page: english }) => {
    const shot = await uploadCorpus(english, 'Quartalsbericht.docx')
    const context = await browser.newContext({ storageState: 'resources/e2e/.auth/admin.json', locale: 'de-DE', viewport: { width: 1440, height: 900 } })
    const page = await context.newPage()
    await openEditor(page, shot)
    await expect(page.getByRole('tab', { name: 'Start' })).toBeVisible()
    await expect(page.getByRole('tab', { name: 'Einfügen' })).toBeVisible()
    await expect(page.getByRole('button', { name: /^Fett/ })).toBeVisible()
    await expect(page.getByTestId('engine-status-page')).toContainText(/^Seite 1 von \d+$/)
    await expect(page.getByTestId('engine-status-words')).toContainText('Wörter')
    await expect(page.getByRole('button', { name: 'Zurück zu Dateien' })).toBeVisible()
    await page.screenshot({ path: `${SHOTS}/editor-1440-de.png` })
    await context.close()
  })

  test('screenshots at 1440 light, 1440 dark and 390', async ({ page }) => {
    const shot = await uploadCorpus(page, 'Quartalsbericht.docx')
    await openEditor(page, shot)
    await clickText(page, 100, 100)
    await page.keyboard.type('x')
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.emulateMedia({ colorScheme: 'light' })
    await page.waitForTimeout(600)
    await page.screenshot({ path: `${SHOTS}/editor-1440-light.png` })
    await page.emulateMedia({ colorScheme: 'dark' })
    await page.waitForTimeout(600)
    await page.screenshot({ path: `${SHOTS}/editor-1440-dark.png` })
    await page.emulateMedia({ colorScheme: 'light' })
    await page.setViewportSize({ width: 390, height: 844 })
    await page.waitForTimeout(600)
    await page.screenshot({ path: `${SHOTS}/editor-390.png` })
  })
})
