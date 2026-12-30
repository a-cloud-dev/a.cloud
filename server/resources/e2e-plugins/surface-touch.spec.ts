import { expect, test, type Page } from '@playwright/test'
import { answered, inside, menu, openAsking, ready } from './asking.ts'
import { painted, timePasses } from '../e2e/support/moments.ts'

const A_MOMENT_MS = 1000

test.use({ hasTouch: true })
test.skip(({ browserName }) => browserName !== 'chromium', 'only Chromium lets a test hold a finger down')

test.beforeEach(({ page }) => openAsking(page))

async function finger(page: Page) {
  const row = inside(page).getByText('Row')
  const box = await row.boundingBox()
  const at = { x: (box?.x ?? 0) + 60, y: (box?.y ?? 0) + 30 }
  const touches = await page.context().newCDPSession(page)
  return {
    row,
    at,
    down: () => touches.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at] }),
    move: (y: number) => touches.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: at.x, y: at.y + y }] }),
    up: () => touches.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }),
  }
}

test('a long press opens the menu once the finger is lifted, and nothing else does', async ({ page }) => {
  await ready(page)
  await timePasses(page, A_MOMENT_MS)
  const { row, at, down, move, up } = await finger(page)
  await expect(row).toHaveText('Row')

  await down()
  await expect(row).toHaveAttribute('data-held')
  await expect(menu(page)).toBeHidden()
  await up()
  await expect(menu(page)).toBeVisible()
  await expect(row).not.toHaveAttribute('data-held')
  const shown = await menu(page).boundingBox()
  expect(Math.abs((shown?.x ?? 0) - at.x)).toBeLessThanOrEqual(8)
  expect(Math.abs((shown?.y ?? 0) - at.y)).toBeLessThanOrEqual(8)
  await expect(page.getByRole('menuitem', { name: 'Edit' })).toHaveText('EditE')
  await page.getByRole('menuitem', { name: 'Delete' }).tap()
  await expect(answered(page)).toHaveText('"remove"')

  await down()
  await up()
  await expect(answered(page)).toHaveText('"clicked"')
  await expect(menu(page)).toBeHidden()

  await down()
  await move(40)
  await timePasses(page, A_MOMENT_MS)
  await expect(row).not.toHaveAttribute('data-held')
  await up()
  await painted(page)
  await expect(menu(page)).toBeHidden()
})
