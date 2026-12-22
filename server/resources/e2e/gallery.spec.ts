import type { ChildProcess } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { resolve } from 'node:path'
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { GALLERY as BASE, startGallery, stopGallery } from './support/gallery'

const ROOT = resolve(import.meta.dirname, '../..')
const SHOTS = resolve(ROOT, '../artifacts/ui/gallery')

test.use({ storageState: { cookies: [], origins: [] }, baseURL: BASE })
test.describe.configure({ mode: 'serial' })

let gallery: ChildProcess | null = null

test.beforeAll(async () => {
  gallery = await startGallery()
  mkdirSync(SHOTS, { recursive: true })
})

test.afterAll(() => stopGallery(gallery))

async function unreadable(page: Page): Promise<string[]> {
  const results = await new AxeBuilder({ page }).withRules(['color-contrast']).analyze()
  return results.violations.flatMap((violation) => violation.nodes.map((node) => `${violation.id}: ${node.html.slice(0, 160)}`))
}

for (const theme of ['light', 'dark'] as const) {
  for (const density of ['dense', 'touch'] as const) {
    for (const lang of ['en', 'de'] as const) {
      test(`every state is readable and shown: ${theme}, ${density}, ${lang}`, async ({ browser }) => {
        const context = await browser.newContext({ baseURL: BASE, viewport: { width: 1200, height: 900 }, hasTouch: density === 'touch', isMobile: density === 'touch', colorScheme: theme })
        const page = await context.newPage()
        await page.goto(`/gallery.html?theme=${theme}&density=${density}&lang=${lang}`)
        await expect(page.locator('[data-demo]').first()).toBeVisible()
        expect(await unreadable(page), 'resting states').toEqual([])
        await page.screenshot({ path: `${SHOTS}/gallery-${theme}-${density}-${lang}.png`, fullPage: true })
        const names = await page.locator('[data-demo]').evaluateAll((cells) => cells.map((cell) => cell.getAttribute('data-demo') ?? ''))
        for (const name of names) {
          const trigger = page.locator(`[data-demo="${name}"] button[aria-haspopup], [data-demo="${name}"] button[aria-label="Colours"], [data-demo="${name}"] button[aria-label="Table size"]`).first()
          if ((await trigger.count()) === 0) continue
          await trigger.click()
          await page.waitForTimeout(250)
          expect(await unreadable(page), `${name} open`).toEqual([])
          await page.screenshot({ path: `${SHOTS}/${name.toLowerCase().replace(/ /g, '-')}-${theme}-${density}-${lang}.png` })
          await page.keyboard.press('Escape')
          await page.waitForTimeout(150)
        }
        await context.close()
      })
    }
  }
}
