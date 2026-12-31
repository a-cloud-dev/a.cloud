import AxeBuilder from '@axe-core/playwright'
import { expect, type Page, test } from '@playwright/test'
import { settled } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const shots = process.env.SHOTS_DIR ?? 'test-results/shots'

const VIEWS: [string, string, (page: Page) => Promise<void>][] = [
  ['notes', '/apps/notes', async (page) => {
    await page.getByRole('button', { name: 'Add' }).click()
    await expect(page.getByRole('alert')).toBeVisible()
  }],
  ['editor', '/apps/showcase/1', async (page) => expect(page.getByLabel('Title')).toBeVisible()],
  ['dialog', '/apps/showcase/1', async (page) => {
    await page.getByRole('button', { name: 'Delete' }).click()
    await expect(page.getByRole('dialog')).toBeVisible()
  }],
  ['board', '/apps/showcase/board?cards=40', async (page) => {
    await page.getByRole('button', { name: /^Card 1:/ }).focus()
    await page.keyboard.press('Space')
    await page.keyboard.press('ArrowRight')
  }],
  ['stopped', '/apps/unknown', async (page) => expect(page.getByRole('alert')).toBeVisible()],
]

async function violations(page: Page): Promise<string[]> {
  const found = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()
  return found.violations.map((violation) => `${violation.id}: ${violation.nodes.map((node) => node.target.join(' ')).join(', ')}`)
}

test('no axe findings on core pages', async ({ page }) => {
  await enter(page)
  for (const path of ['/files/recent', '/account']) {
    await page.goto(path)
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    expect.soft(await violations(page), path).toEqual([])
  }
})

for (const scheme of ['light', 'dark'] as const) {
  for (const width of [375, 1440]) {
    test(`no axe findings, ${scheme} at ${width}`, async ({ page }, info) => {
      await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' })
      await enter(page)
      await page.setViewportSize({ width, height: 800 })
      for (const [name, path, prepare] of VIEWS) {
        await page.goto(path)
        await expect(page.locator('h1, [data-slot=empty]').first()).toBeVisible()
        await prepare(page)
        await page.mouse.move(0, 0)
        await settled(page)
        expect.soft(await violations(page), name).toEqual([])
        expect.soft(await page.evaluate(() => document.documentElement.scrollWidth), `${name} overflows`).toBeLessThanOrEqual(width)
        await page.screenshot({ path: `${shots}/${info.project.name}-${name}-${scheme}-${width}.png` })
      }
    })
  }
}

test('notes and editor work with the keyboard only', async ({ page }) => {
  await enter(page)
  await page.goto('/apps/notes')
  const title = page.getByLabel('Title')
  await expect(title).toBeVisible()
  const tabTo = async (target: ReturnType<Page['getByRole']>) => {
    for (let step = 0; step < 60; step++) {
      if (await target.evaluate((element) => element === document.activeElement)) return
      await page.keyboard.press(info.project.name === 'webkit' ? 'Alt+Tab' : 'Tab')
    }
    throw new Error('not reachable with Tab')
  }
  const info = test.info()
  await tabTo(title)
  await page.keyboard.type('Typed only')
  await tabTo(page.getByRole('button', { name: 'Add' }))
  await page.keyboard.press('Enter')
  const link = page.getByRole('link', { name: 'Typed only' })
  await expect(link).toBeVisible()
  await page.goto('/apps/showcase/1')
  const remove = page.getByRole('button', { name: 'Delete' })
  await expect(remove).toBeVisible()
  await tabTo(remove)
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(remove).toBeFocused()
})
