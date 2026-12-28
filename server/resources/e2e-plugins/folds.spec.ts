import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const start = async (page: Page, width = 1200) => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto('/apps/easel/folds')
  await expect(page.getByText('What was decided')).toBeVisible()
}

const row = (page: Page, name: RegExp) => page.getByRole('button', { name })
const lamp = (page: Page) => page.getByText('They asked for a second lamp.')

for (const width of [1200, 375])
  test(`a press anywhere on the title row of a fold opens and closes it, on ${width} pixels`, async ({ page }) => {
    await start(page, width)
    const asked = row(page, /^What the pilots/)
    await expect(asked).toHaveAttribute('aria-expanded', 'false')
    const box = await asked.boundingBox()
    if (!box) throw new Error('it has no box')
    await page.mouse.click(box.x + box.width - 4, box.y + box.height / 2)
    await expect(lamp(page)).toBeVisible()
    await expect(asked).toHaveAttribute('aria-expanded', 'true')
    await page.mouse.click(box.x + 80, box.y + box.height / 2)
    await expect(lamp(page)).toBeHidden()
    await page.mouse.click(box.x + 16, box.y + box.height / 2)
    await expect(lamp(page)).toBeVisible()
    await expect(page.getByText('Told: nothing')).toBeVisible()
  })

test('enter and space open and close a fold, which keeps the focus', async ({ page }) => {
  await start(page)
  const asked = row(page, /^What the pilots/)
  await asked.focus()
  await page.keyboard.press('Enter')
  await expect(lamp(page)).toBeVisible()
  await expect(asked).toBeFocused()
  await page.keyboard.press('Space')
  await expect(lamp(page)).toBeHidden()
  await expect(asked).toBeFocused()
})

test('marking words of the title does not turn a fold, neither by dragging nor by a double press', async ({ page }) => {
  await start(page)
  const decided = row(page, /^What was decided/)
  const box = await decided.boundingBox()
  if (!box) throw new Error('it has no box')
  await page.mouse.move(box.x + 42, box.y + box.height / 2)
  await page.mouse.down()
  await page.mouse.move(box.x + 120, box.y + box.height / 2, { steps: 5 })
  await page.mouse.up()
  expect(await page.evaluate(() => getSelection()?.toString().length)).toBeGreaterThan(3)
  await expect(decided).toHaveAttribute('aria-expanded', 'true')
  await page.mouse.click(box.x + 300, box.y + box.height / 2)
  await expect(decided).toHaveAttribute('aria-expanded', 'false')
  await page.waitForTimeout(600)
  await page.mouse.dblclick(box.x + 60, box.y + box.height / 2)
  await expect(decided).toHaveAttribute('aria-expanded', 'false')
})

test('a link in the title of a fold leads away', async ({ page }) => {
  await start(page)
  await page.getByText('crew list').click()
  await expect(page).toHaveURL(/\/apps\/easel\/crew$/)
})
