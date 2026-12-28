import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const start = async (page: Page, width: number) => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto('/apps/easel/remarks')
  await expect(page.getByText('It is ordered.')).toBeVisible()
}

const leftOf = (page: Page, name: string) => page.getByRole('article', { name }).evaluate((element) => element.getBoundingClientRect().left)

for (const width of [1200, 340])
  test(`answers stand one step to the right and answers to them no further, on ${width} pixels`, async ({ page }) => {
    await start(page, width)
    const [mira, pia, jonas] = [await leftOf(page, 'Mira Holm'), await leftOf(page, 'Pia Nordmann-Kleinschmidt'), await leftOf(page, 'Jonas Brandt')]
    expect(pia).toBe(mira + 32)
    expect(jonas).toBe(pia)
    await expect(page.getByRole('article', { name: 'Pia Nordmann-Kleinschmidt' })).toHaveAttribute('aria-current', 'true')
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width)
  })

test('the actions of a comment show under the pointer, and only its own', async ({ page }) => {
  await start(page, 1200)
  const edit = page.getByRole('article', { name: 'Mira Holm' }).getByRole('button', { name: 'Edit' })
  const shown = async () => Promise.all((await edit.all()).map((button) => button.evaluate((element) => getComputedStyle(element.parentElement ?? element).opacity)))
  expect(await shown()).toEqual(['0', '0'])
  await page.getByText('The lamp at the end').hover()
  await expect.poll(shown).toEqual(['1', '0'])
  await edit.first().click()
  await expect(page.getByText('Mira: edit')).toBeVisible()
})

test('on a phone the actions of a comment are one menu, and after a removal the keyboard goes on', async ({ page }) => {
  await start(page, 375)
  await page.getByRole('button', { name: 'Actions of Pia Nordmann-Kleinschmidt' }).click()
  await page.getByRole('menuitem', { name: 'Delete' }).click()
  await expect(page.getByText('It is ordered.')).toHaveCount(0)
  await expect(page.getByText('Pia: delete')).toBeVisible()
  await expect(page.locator('body')).not.toBeFocused()
})

test('the quoted passage stands at the edge of the text', async ({ page }) => {
  await start(page, 1200)
  const left = (words: string) => page.getByText(words).first().evaluate((element) => element.getBoundingClientRect().left)
  await expect.poll(async () => (await left('the north quay')) - (await left('The lamp at the end'))).toBe(0)
})
