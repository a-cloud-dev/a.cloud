import { expect, test, type Locator, type Page } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const LATE_MS = 300
const WORDS = 'the tide turns at noon'

test.beforeEach(async ({ page }) => {
  await enter(page)
  await page.goto('/apps/showcase/echo')
  await page.route('**/apps/showcase/echo', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, LATE_MS))
    await route.continue()
  })
})

const field = (page: Page, name: string) => page.getByRole('main').getByRole(name === 'Find' ? 'searchbox' : 'textbox', { name, exact: true })
const shown = (one: Locator) => one.evaluate((element) => (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement ? element.value : (element.textContent ?? '')))
const kept = (page: Page, words: string) => expect(page.getByText(/^Server: /)).toContainText(words, { timeout: 20_000 })

for (const name of ['Name', 'Note', 'Heading', 'Text'])
  test(`fast words in ${name} stay although the server answers late`, async ({ page }) => {
    const one = field(page, name)
    await one.focus()
    for (let at = 1; at <= WORDS.length; at += 1) {
      await page.keyboard.type(WORDS.charAt(at - 1), { delay: 30 })
      expect(await shown(one)).toBe(WORDS.slice(0, at))
    }
    await kept(page, WORDS)
    expect(await shown(one)).toBe(WORDS)
    await page.reload()
    await expect.poll(() => shown(one)).toBe(WORDS)
  })

for (const name of ['Points', 'Guest, North'])
  test(`words typed into ${name} again before the answer stay`, async ({ page }) => {
    const one = field(page, name)
    await one.focus()
    await page.keyboard.type('twelve')
    await page.keyboard.press('Enter')
    await one.focus()
    await page.keyboard.press('End')
    await page.keyboard.type(' or thirteen', { delay: 60 })
    expect(await shown(one)).toBe('twelve or thirteen')
    await page.keyboard.press('Enter')
    await kept(page, 'twelve or thirteen')
    await expect.poll(() => shown(one)).toBe('twelve or thirteen')
  })

test('a search goes on while the last one is still on its way', async ({ page }) => {
  const one = field(page, 'Find')
  await one.focus()
  await page.keyboard.type('pier')
  await page.keyboard.press('Enter')
  await page.keyboard.type(' four', { delay: 80 })
  await kept(page, '"find":"pier"')
  expect(await shown(one)).toBe('pier four')
})

test('a tick stays while the server answers late', async ({ page }) => {
  const one = page.getByRole('checkbox', { name: 'Ready' })
  await one.focus()
  await one.evaluate((box) => {
    const seen: boolean[] = []
    Object.assign(window, { seen })
    const look = () => {
      if (box instanceof HTMLInputElement) seen.push(box.checked)
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  })
  await page.keyboard.press('Space')
  await kept(page, '"ready":true')
  await painted(page)
  const seen = await page.evaluate(() => Reflect.get(window, 'seen').join())
  expect(seen).toMatch(/^(false,)*(true,)*true$/)
})
