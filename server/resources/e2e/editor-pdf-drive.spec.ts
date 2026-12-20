import { readFileSync } from 'node:fs'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { row, seedWorkspace, signIn } from './helpers'

const fixture = readFileSync(new URL('../../tests/fixtures/pdf/form.pdf', import.meta.url))
const name = 'application-form.pdf'

async function openFromDrive(page: Page): Promise<void> {
  const pattern = /^\/office\/\d+$/
  await row(page, /application-form\.pdf/).getByRole('button', { name, exact: true }).click()
  await expect(page).toHaveURL((url) => pattern.test(url.pathname) && !url.searchParams.has('core'))
  await expect(page.getByTestId('engine-editor')).toBeVisible({ timeout: 90_000 })
  await expect(page.getByTestId('engine-status-page')).toHaveText('Page 1 of 1')
}

async function expectRenderedInk(frame: Locator): Promise<void> {
  await expect.poll(async () => frame.locator('canvas[data-strip]').evaluateAll((strips) =>
    strips.some((strip) => {
      if (!(strip instanceof HTMLCanvasElement)) return false
      const pixels = strip.getContext('2d')?.getImageData(0, 0, strip.width, strip.height).data
      if (!pixels) return false
      for (let i = 0; i < pixels.length; i += 4) {
        if (pixels[i + 3] > 200 && pixels[i] < 180 && pixels[i + 1] < 180 && pixels[i + 2] < 180) return true
      }
      return false
    }),
  ), { timeout: 25_000 }).toBe(true)
}

function isLandscape(frame: Locator): Promise<boolean> {
  return frame.evaluate((page) => page.clientWidth > page.clientHeight)
}

test('Drive opens and renders a PDF, then reopens its saved rotation', async ({ page }) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires the real a.cloud server and PDF WASM artifact')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'PDF acceptance')
  const folder = `/files/folders/${folderId}`
  await page.goto(folder)
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'File upload' }).click()
  await (await chooser).setFiles({ name, mimeType: 'application/pdf', buffer: fixture })
  await openFromDrive(page)

  const frame = page.getByTestId('engine-page').first()
  await expect(frame).toBeVisible()
  await expectRenderedInk(frame)
  expect(await isLandscape(frame)).toBe(false)

  const id = new URL(page.url()).pathname.split('/').pop()
  const rail = page.getByTestId('pdf-rail')
  await rail.getByTestId('pdf-thumb-0').click()
  await Promise.all([
    page.waitForResponse((response) =>
      new URL(response.url()).pathname === `/office/${id}/bytes` && response.request().method() === 'PUT' && response.ok(),
    ),
    rail.getByRole('button', { name: 'Rotate page', exact: true }).click(),
  ])
  await expect.poll(() => isLandscape(frame)).toBe(true)

  await page.getByRole('button', { name: 'Back to Files' }).click()
  await expect(page).toHaveURL((url) => url.pathname === folder)
  await openFromDrive(page)
  await expect.poll(() => isLandscape(frame)).toBe(true)
  await expectRenderedInk(frame)
})
