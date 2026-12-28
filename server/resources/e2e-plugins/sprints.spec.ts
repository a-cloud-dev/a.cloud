import { expect, test, type Locator, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const boxOf = async (part: Locator) => {
  const box = await part.boundingBox()
  if (!box) throw new Error('it has no box')
  return box
}

const start = async (page: Page, address: string, width: number) => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto(`/apps/easel/${address}`)
}

const title = (page: Page) => page.getByRole('heading', { name: 'Next up' }).getByRole('button')

test('the whole title row of a section opens and closes it, with the keyboard too, and its buttons stay buttons', async ({ page }) => {
  await start(page, 'sprints', 1200)
  const task = page.getByText('Refund a harbour due')
  await expect(title(page)).toHaveAttribute('aria-expanded', 'false')
  await expect(title(page)).toContainText('Payments and refunds')
  await expect(task).toHaveCount(0)
  const { x, y, width, height } = await boxOf(title(page))
  await page.mouse.click(x + width - 20, y + height / 2)
  await expect(task).toBeVisible()
  await expect(title(page)).toHaveAttribute('aria-expanded', 'true')
  await expect(title(page)).not.toContainText('Payments and refunds')
  await page.keyboard.press('Enter')
  await expect(task).toHaveCount(0)
  await page.keyboard.press('Space')
  await expect(task).toBeVisible()
  await page.getByRole('button', { name: 'Start sprint' }).click()
  await expect(page.getByText('Told: start')).toBeVisible()
  await expect(task).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Later' }).getByRole('button')).toHaveCount(0)
})

test('a folded section is 44 pixels for a finger, and what it says in short is cut', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 375, height: 740 }, hasTouch: true })
  await start(page, 'sprints', 375)
  expect((await boxOf(title(page))).height).toBe(44)
  const short = title(page).getByText('Payments and refunds')
  expect(await short.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true)
  for (const part of [title(page), page.getByRole('button', { name: 'Start sprint' })]) {
    const { x, width } = await boxOf(part)
    expect(x + width).toBeLessThanOrEqual(375)
  }
  await page.close()
})

test('a surface may be as low as one line', async ({ page }) => {
  await start(page, 'sprints', 1200)
  await expect(page.locator('iframe[title="One line"]')).toBeVisible()
  expect((await boxOf(page.locator('iframe[title="One line"]'))).height).toBe(21)
})

for (const counted of [7, 25, 3])
  test(`with 7 at the arrow back an app with ${counted} has one counter, which covers neither the arrow nor the sign`, async ({ browser }) => {
    const page = await browser.newPage({ viewport: { width: 375, height: 740 }, hasTouch: true })
    await start(page, `outbox/opened?counted=${counted}`, 375)
    const back = page.getByRole('button', { name: 'Back to Inbox, 7' })
    await expect(back).toBeVisible()
    const number = page.getByRole('banner').getByText(/^\d+$/)
    await expect(number).toHaveText('7')
    const [arrow, pill, sign] = [await boxOf(back.locator('svg')), await boxOf(number), await boxOf(page.getByRole('banner').getByRole('img', { name: 'Easel', exact: true }))]
    expect(arrow.x + arrow.width).toBeLessThanOrEqual(pill.x)
    expect(pill.x + pill.width).toBeLessThanOrEqual(sign.x)
    await page.close()
  })

test('the last row of a list in a frame can be scrolled above the round button, and the surface is told nothing', async ({ page }) => {
  await start(page, 'outbox', 375)
  const inside = page.frameLocator('iframe[title="Messages"]')
  const list = inside.locator('[data-list]')
  await expect(list).toBeVisible()
  await expect.poll(() => list.evaluate((element) => Number.parseFloat(getComputedStyle(element).paddingBottom))).toBeGreaterThan(60)
  await list.evaluate((element) => element.scrollTo({ top: element.scrollHeight, behavior: 'instant' }))
  const round = page.locator('[data-slot="round-action"]')
  await expect(round).toHaveCSS('opacity', '1')
  await expect(round).toHaveCSS('transform', /none|matrix\(1, 0, 0, 1, 0, 0\)/)
  const last = await boxOf(inside.getByText('Message 200', { exact: true }))
  expect(last.y + last.height).toBeLessThanOrEqual((await boxOf(round)).y)
  await page.setViewportSize({ width: 1200, height: 740 })
  await expect(round).toHaveCount(0)
  await expect(list).toHaveCSS('padding-bottom', '0px')
  await expect(list).toHaveAttribute('data-told', '0')
})
