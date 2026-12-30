import { expect, test } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

for (const width of [1440, 375])
  test(`the names of facts in a dialog of a surface stand there whole beside their values, on ${width} pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await enter(page)
    await page.goto('/apps/easel/asking')
    const inside = page.frameLocator('iframe[title="Drawing"]')
    await expect(inside.locator('output')).toHaveText('"only right after a click or key press in the surface"')
    for (const name of ['Count en', 'Count de', 'Origin']) {
      await inside.getByRole('button', { name, exact: true }).click()
      const terms = page.getByRole('dialog').getByRole('term')
      await expect(terms.first()).toBeVisible()
      for (const term of await terms.all()) {
        const { cut, below, beside } = await term.evaluate((element) => {
          const words = document.createRange()
          words.selectNodeContents(element)
          const [own, text, value] = [element.getBoundingClientRect(), words.getBoundingClientRect(), element.nextElementSibling?.getBoundingClientRect()]
          return { cut: text.right - own.right, below: text.bottom - own.bottom, beside: value ? value.top - own.top : NaN }
        })
        expect(cut).toBeLessThanOrEqual(0.5)
        expect(below).toBeLessThanOrEqual(0.5)
        expect(Math.abs(beside)).toBeLessThanOrEqual(1)
      }
      await page.keyboard.press('Escape')
      await expect(page.getByRole('dialog')).toHaveCount(0)
      await painted(page)
    }
  })
