import { expect, test as base, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const PAGE = '/apps/easel/long-letter'
const SHEET = '**/build/assets/app-*.css'

type Frame = { styled: boolean; bar: number[] }

const test = base.extend({
  page: async ({ page: before, browser, baseURL, locale, viewport }, use) => {
    await enter(before)
    const fresh = await browser.newContext({ baseURL, locale, viewport, storageState: await before.context().storageState() })
    await use(await fresh.newPage())
    await fresh.close()
  },
})

test.beforeEach(({ page }) =>
  page.addInitScript(() => {
    const frames: Frame[] = []
    Object.assign(window, { frames })
    const look = () => {
      const bar = document.querySelector('#app header')?.getBoundingClientRect()
      if (document.querySelector('#app')?.childElementCount) frames.push({ styled: getComputedStyle(document.body).margin === '0px', bar: bar ? [bar.x, bar.y, bar.width, bar.height] : [] })
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  }),
)

const holdBack = (page: Page, ms: number) =>
  page.route(SHEET, async (route) => {
    await new Promise((done) => setTimeout(done, ms))
    await route.continue().catch(() => undefined)
  })
const drawn = (page: Page) => page.evaluate<Frame[]>('frames')
const answer = (page: Page) => page.getByRole('button', { name: 'Answer' })
const isStyled = (page: Page) => page.evaluate(() => getComputedStyle(document.body).margin === '0px')

test('a page whose stylesheet comes late is not drawn before it, and nothing jumps', async ({ page }) => {
  await holdBack(page, 1500)
  await page.goto(PAGE, { waitUntil: 'commit' })
  await expect(answer(page)).toBeVisible()
  const frames = await drawn(page)
  expect(frames.filter(({ styled }) => !styled)).toEqual([])
  const places = frames.map(({ bar }) => bar).filter((bar) => bar.length > 0)
  expect(places.length).toBeGreaterThan(0)
  expect(new Set(places.map(String)).size).toBe(1)
})

test('a page whose stylesheet fails is drawn at once without it', async ({ page }) => {
  await page.route(SHEET, (route) => route.abort())
  await page.goto(PAGE, { waitUntil: 'commit' })
  await expect(answer(page)).toBeVisible({ timeout: 2500 })
  expect(await isStyled(page)).toBe(false)
})

test('a page waits three seconds for its stylesheet, is drawn then, and takes it when it comes', async ({ page }) => {
  await holdBack(page, 8000)
  await page.goto(PAGE, { waitUntil: 'commit' })
  await expect(answer(page)).toBeVisible({ timeout: 6500 })
  expect(await isStyled(page)).toBe(false)
  await expect.poll(() => isStyled(page), { timeout: 15_000 }).toBe(true)
})
