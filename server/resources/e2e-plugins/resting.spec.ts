import { expect, test, type Page } from '@playwright/test'
import { timePasses } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const bar = (page: Page) => page.getByRole('toolbar', { name: 'Actions for the selection' })
const row = (page: Page, letter: number) => page.getByRole('listitem').filter({ has: page.getByText(`Letter ${letter}`, { exact: true }) })
const tick = (page: Page, letter: number) => row(page, letter).getByRole('checkbox').click()
const top = (page: Page) => row(page, 1).evaluate((one) => one.getBoundingClientRect().top)

const start = async (page: Page, query: string) => {
  await enter(page)
  await page.goto(`/apps/easel/resting?${query}`)
  await expect(row(page, 1)).toBeVisible()
}

for (const width of [1440, 375])
  for (const shape of ['tabs', 'chips', 'nothing'])
    for (const filled of ['', '&filled'])
      test(`choosing the first row moves nothing: ${shape}${filled} on ${width} pixels`, async ({ page }) => {
        await page.setViewportSize({ width, height: 740 })
        await start(page, `shape=${shape}${filled}`)
        const before = await top(page)
        await tick(page, 1)
        await expect(bar(page).getByRole('status')).toHaveText('1 selected')
        expect(await top(page)).toBe(before)
        await bar(page).getByRole('button', { name: 'Archive' }).click()
        await expect(page.getByText('Last opened: archive 1')).toBeAttached()

        await page.getByText('Letter 40', { exact: true }).scrollIntoViewIfNeeded()
        await expect(bar(page)).toBeInViewport({ ratio: 1 })
        await bar(page).getByRole('button', { name: 'Clear selection' }).click()
        await expect(bar(page)).toHaveCount(0)
        await page.getByText('Letter 1', { exact: true }).scrollIntoViewIfNeeded()
      })

test('what rests cannot be reached while rows are chosen, and is back afterwards', async ({ page }) => {
  await start(page, 'shape=tabs')
  await tick(page, 1)
  await expect(page.getByRole('tab', { name: 'New' })).toHaveCount(0)
  await bar(page).getByRole('button', { name: 'Clear selection' }).click()
  await expect(page.getByRole('tab', { name: 'New' })).toBeVisible()
})

test('with nothing at rest the bar lies over the top bar, and that comes back', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 740 })
  await start(page, 'shape=nothing&filled')
  const head = await page.getByRole('banner').first().boundingBox()
  await tick(page, 1)
  const box = await bar(page).boundingBox()
  expect(box?.y).toBeGreaterThanOrEqual(head?.y ?? 0)
  expect((box?.y ?? 0) + (box?.height ?? 0)).toBeLessThanOrEqual((head?.y ?? 0) + (head?.height ?? 0))
  const isReached = () => page.getByRole('button', { name: 'Main menu' }).evaluate((button) => {
    button.focus()
    return button === document.activeElement
  })
  expect(await isReached()).toBe(false)
  await bar(page).getByRole('button', { name: 'Clear selection' }).click()
  await expect.poll(isReached).toBe(true)
})

test('the picture of a person keeps its size in a row on a phone, and the row its height', async ({ page }) => {
  await start(page, 'shape=tabs')
  const picture = row(page, 1).locator('[data-slot="avatar"]')
  const heights = async () => [(await picture.boundingBox())?.height, (await row(page, 1).boundingBox())?.height]
  const wide = await heights()
  expect(wide[0]).toBe(32)
  await page.setViewportSize({ width: 375, height: 740 })
  await expect(page.getByRole('button', { name: 'Main menu' })).toBeVisible()
  expect(await heights()).toEqual(wide)
})

test.describe('with a finger', () => {
  test.use({ hasTouch: true, viewport: { width: 375, height: 740 } })
  test.skip(({ browserName }) => browserName !== 'chromium', 'only Chromium lets a test hold a finger down')

  async function finger(page: Page) {
    const box = await page.getByText('Letter 2', { exact: true }).boundingBox()
    const at = { x: (box?.x ?? 0) + 20, y: (box?.y ?? 0) + 8 }
    const touches = await page.context().newCDPSession(page)
    const send = (type: 'touchStart' | 'touchMove' | 'touchEnd', dy = 0) => touches.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x: at.x, y: at.y + dy }] })
    return send
  }
  const opened = (page: Page) => page.getByText('Last opened:')
  const LONGER_THAN_A_HOLD_MS = 1000

  test.beforeEach(({ page }) => page.clock.install())

  test('a long press starts choosing while the finger is still down, and does not open the row', async ({ page }) => {
    await start(page, 'shape=tabs')
    const send = await finger(page)
    await send('touchStart')
    await expect(bar(page).getByRole('status')).toHaveText('1 selected')
    await send('touchEnd')
    await tick(page, 3)
    await expect(bar(page).getByRole('status')).toHaveText('2 selected')
    await expect(opened(page)).toHaveText('Last opened: nothing')
  })

  test('a tap opens the row, and a finger that moves scrolls', async ({ page }) => {
    await start(page, 'shape=tabs')
    await page.getByText('Letter 2', { exact: true }).tap()
    await expect(opened(page)).toHaveText('Last opened: letter 2')
    const send = await finger(page)
    await send('touchStart')
    await send('touchMove', -40)
    await timePasses(page, LONGER_THAN_A_HOLD_MS)
    await expect(bar(page)).toHaveCount(0)
    await send('touchEnd')
    await expect(bar(page)).toHaveCount(0)
  })
})
