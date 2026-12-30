import { expect, test } from './fixtures'
import { signIn } from './helpers'
import { faultsOf } from './support/faults'
import { installProbe, openProbeShelf } from './support/probe'
import type { Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'plugin-page' })

let shelf: Shelf

test.beforeAll(async () => {
  test.setTimeout(600_000)
  shelf = await openProbeShelf()
})

test.afterAll(() => shelf.close())

test('the page of an installed plugin shows its table and its form changes it', async ({ page }) => {
  test.setTimeout(300_000)
  const failures = faultsOf(page)
  page.on('console', (message) => {
    if (message.type() === 'error') failures.push(message.text())
  })
  await signIn(page)

  await test.step('add the registry, trust it and install from the store', () => installProbe(page, shelf))

  await test.step('the page shows the table and saves through its form', async () => {
    await page.goto('/apps/page-probe')
    await expect(page.getByRole('heading', { name: 'Notes', exact: true })).toBeVisible()
    await expect(page.getByText('No notes yet')).toBeVisible()
    const logo = /\/apps\/page-probe\/logo\/[0-9a-f]{64}$/
    await expect(page.getByRole('banner').locator('img[src*="/apps/page-probe/logo/"]')).toHaveAttribute('src', logo)
    await page.getByRole('button', { name: 'Apps', exact: true }).click()
    const entry = page.getByRole('dialog').getByRole('link', { name: 'Page probe' })
    await expect(entry.locator('img')).toHaveAttribute('src', logo)
    await expect.poll(() => entry.locator('img').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0)
    await page.keyboard.press('Escape')
    const second = await page.context().newPage()
    await second.goto('/apps/page-probe')
    await expect(second.getByText('No notes yet')).toBeVisible()
    const areByHand: boolean[] = []
    page.on('request', (request) => {
      if (request.method() === 'POST' && request.url().endsWith('/apps/page-probe/notes')) areByHand.push(request.headers()['x-plugin-by-hand'] === '1')
    })
    const title = page.getByLabel('Title')
    await page.getByRole('button', { name: 'Add' }).click()
    await expect(page.getByText('a note needs a title')).toBeVisible()
    await title.fill('Lamp')
    await page.getByRole('button', { name: 'Add' }).click()
    await expect(page.getByRole('link', { name: 'Lamp', exact: true })).toBeVisible()
    await expect(title).toHaveValue('')
    await title.fill('Vase')
    await title.press('Enter')
    await expect(page.getByRole('link', { name: 'Vase', exact: true })).toBeVisible()
    expect(areByHand).toEqual([true, true, true])
    await expect(second.getByRole('link', { name: 'Lamp', exact: true })).toBeVisible()
    await second.close()
    await page.getByRole('link', { name: 'Lamp', exact: true }).click()
    await expect(page.getByRole('heading', { name: 'Lamp', exact: true })).toBeVisible()
    await expect(page).toHaveURL(/\/apps\/page-probe\/\d+$/)

    const pixel = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64')
    await page.locator('input[type="file"]').setInputFiles({ name: 'dot.png', mimeType: 'image/png', buffer: pixel })
    await page.getByRole('button', { name: 'Attach' }).click()
    const picture = page.getByRole('img', { name: 'Picture' })
    await expect(picture).toHaveAttribute('src', /\/apps\/page-probe\/files\//)
    await expect.poll(() => picture.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(1)
  })

  expect(failures.filter((failure) => !failure.includes('422'))).toEqual([])
})
