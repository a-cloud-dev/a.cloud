import { expect, test, type Locator, type Page } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const drawing = (colour: string) => `<svg xmlns="http://www.w3.org/2000/svg" width="800" height="500"><rect width="800" height="500" fill="${colour}"/><circle cx="400" cy="250" r="120" fill="white"/></svg>`

const start = async (page: Page, address: string, width: number) => {
  await page.setViewportSize({ width, height: 740 })
  await page.route('**/apps/easel/files/*', (route) => route.fulfill({ contentType: 'image/svg+xml', body: drawing(route.request().url().includes('crane') ? 'darkorange' : 'steelblue') }))
  await enter(page)
  await page.goto(`/apps/easel/${address}`)
  await expect(page.getByRole('list', { name: 'Attached files' })).toBeVisible()
}

const boxOf = async (part: Locator) => {
  const box = await part.boundingBox()
  if (!box) throw new Error('it has no box')
  return box
}

const large = (page: Page) => page.getByRole('dialog', { name: 'Attached files' })

for (const width of [1200, 375])
  test(`attached files are tiles or rows with picture or kind, name and size, on ${width} pixels`, async ({ page }) => {
    await start(page, 'attached', width)
    const list = page.getByRole('list', { name: 'Attached files' })
    await expect(list.getByRole('listitem')).toHaveCount(4)
    await expect(list.getByText('1.2 MB · Pia Nord')).toBeVisible()
    const [first, second] = [await boxOf(list.getByRole('listitem').nth(0)), await boxOf(list.getByRole('listitem').nth(1))]
    expect(second.y).toBe(first.y)
    expect(second.height).toBe(first.height)
    await page.getByRole('button', { name: 'As rows' }).click()
    await expect(page.locator('[data-slot=attached-file]')).toHaveCount(0)
    const heights = await Promise.all((await list.getByRole('listitem').all()).map(async (row) => (await boxOf(row)).height))
    expect(Math.max(...heights) - Math.min(...heights)).toBeLessThanOrEqual(1)
    expect(Math.max(...heights)).toBeLessThanOrEqual(45)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width)
  })

test('a picture opens large, the arrows lead to the next one, and escape comes back to the file', async ({ page }) => {
  await start(page, 'attached', 1200)
  const quay = page.getByRole('button', { name: /^Quay in the morning/ })
  await quay.focus()
  await page.keyboard.press('Enter')
  await expect(large(page).getByRole('img', { name: 'Quay in the morning.png' })).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await expect(large(page).getByRole('img', { name: 'Crane.png' })).toBeVisible()
  const saved = page.waitForEvent('download')
  await large(page).getByRole('button', { name: 'Download' }).click()
  expect((await saved).suggestedFilename()).toContain('Crane')
  await page.keyboard.press('Escape')
  await expect(large(page)).toHaveCount(0)
  await expect(quay).toBeFocused()
})

test('a picture the page does not have yet appears in the open window once the app has fetched it', async ({ page }) => {
  await start(page, 'attached?late', 1200)
  await page.getByRole('button', { name: /^Crane/ }).click()
  await expect(large(page).getByRole('img', { name: 'Crane.png' })).toBeVisible()
})

test('a file has a menu with download, the entries of the app and remove, and the next file gets the focus', async ({ page }) => {
  await start(page, 'attached', 1200)
  await page.getByRole('button', { name: 'Actions of Tides.xlsx' }).click()
  await expect(page.getByRole('menuitem')).toHaveText(['Download', 'Save to Files', 'Remove'])
  await page.getByRole('menuitem', { name: 'Save to Files' }).click()
  await expect(page.getByText('keep 4')).toBeVisible()
  await expect(page.getByRole('menu')).toHaveCount(0)
  await page.getByRole('button', { name: 'Actions of Crane.png' }).click()
  await page.getByRole('menuitem', { name: 'Remove' }).click()
  await expect(page.getByRole('list', { name: 'Attached files' }).getByRole('listitem')).toHaveCount(3)
  await expect(page.getByRole('button', { name: /^Tides/ })).toBeFocused()
})

test('where only removing is left a file has a cross, and a press downloads what is no picture', async ({ page }) => {
  await start(page, 'attached?plain', 375)
  await page.getByRole('button', { name: 'As rows' }).click()
  await expect(page.getByRole('link', { name: /^Tides/ })).toHaveAttribute('download')
  await page.getByRole('button', { name: 'Remove Tides.xlsx' }).click()
  await expect(page.getByRole('listitem').filter({ hasText: 'Tides' })).toHaveCount(0)
})

test('attached files keep their place while their part arrives', async ({ page }) => {
  let arrive = () => {}
  const arrived = new Promise<void>((resolve) => (arrive = resolve))
  await page.route(/\/attachments-[\w-]{8}\.js/, async (route) => {
    await arrived
    await route.continue()
  })
  await page.setViewportSize({ width: 1200, height: 740 })
  await enter(page)
  await page.goto('/apps/easel/attached')
  const below = page.getByText('What stands below the files.')
  await expect(below).toBeVisible()
  const before = (await boxOf(below)).y
  arrive()
  await expect(page.getByRole('list', { name: 'Attached files' })).toBeVisible()
  expect(Math.abs((await boxOf(below)).y - before)).toBeLessThanOrEqual(2)
})

for (const address of ['attached', 'attached?plain'])
  test(`a picture named elsewhere on the page opens in the same viewer, again after it was closed, on ${address}`, async ({ page }) => {
    await start(page, address, 1200)
    const named = page.getByRole('button', { name: 'See the crane' })
    for (const next of ['Quay in the morning.png', 'Crane.png']) {
      await named.click()
      await expect(large(page).getByRole('img', { name: 'Crane.png' })).toBeVisible()
      await page.keyboard.press('ArrowLeft')
      await expect(large(page).getByRole('img', { name: 'Quay in the morning.png' })).toBeVisible()
      if (next === 'Crane.png') await page.keyboard.press('ArrowRight')
      await expect(large(page).getByRole('img', { name: next })).toBeVisible()
      await page.keyboard.press('Escape')
      await expect(large(page)).toHaveCount(0)
      await expect(page.getByText('Closed', { exact: true })).toBeVisible()
      await painted(page)
    }
  })
