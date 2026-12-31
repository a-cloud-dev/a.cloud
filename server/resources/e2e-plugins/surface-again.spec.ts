import { expect, test, type Page } from '@playwright/test'
import { clickIsOver, nextAnswer, tellsWithoutLooking } from './activation.ts'
import { enter } from './shell.ts'

const REFUSED = 'only right after a click or key press in the surface'

const inside = (page: Page, title = 'Drawing') => page.frameLocator(`iframe[title="${title}"]`)
const press = (page: Page, name: string) => inside(page).getByRole('button', { name, exact: true })
const answered = (page: Page, title?: string) => inside(page, title).locator('output')
const pier = (page: Page) => page.getByRole('dialog', { name: 'Name of the pier' })

async function answerWithoutLooking(page: Page, act: () => Promise<unknown>) {
  const answer = nextAnswer(page)
  await act()
  expect(await answer).toBe(JSON.stringify(REFUSED))
}

async function confirm(page: Page, name: string) {
  await pier(page).getByRole('textbox', { name: 'Name' }).fill(name)
  await clickIsOver(page)
  await pier(page).getByRole('button', { name: 'Save' }).click()
}

test.describe('a drawing that asks', () => {
  test.beforeEach(async ({ page }) => {
    await tellsWithoutLooking(page)
    await enter(page)
    await page.goto('/apps/easel/asking')
    await expect(answered(page)).toHaveText(`"${REFUSED}"`)
    await expect(answered(page, 'Other drawing')).toHaveText(`"${REFUSED}"`)
  })

  test('asks again with the reason, however long the person took, as often as they confirm', async ({ page }) => {
    await press(page, 'Again').click()
    await confirm(page, 'Pier 8')
    await expect(pier(page)).toContainText('There is no such pier')
    await confirm(page, 'Pier 9')
    await expect(pier(page)).toContainText('There is no such pier')
    await confirm(page, 'Pier 7')
    await expect(answered(page)).toHaveText('{"name":"Pier 7"}')
    await expect(pier(page)).toBeHidden()
  })

  for (const way of ['Cancel', 'Escape'] as const)
    test(`asks nothing more after ${way}`, async ({ page }) => {
      await press(page, 'Insists').click()
      await expect(pier(page)).toBeVisible()
      await clickIsOver(page)
      await answerWithoutLooking(page, () => (way === 'Escape' ? page.keyboard.press('Escape') : pier(page).getByRole('button', { name: 'Cancel' }).click()))
      await expect(pier(page)).toBeHidden()
      await expect(answered(page)).toHaveText(`"${REFUSED}"`)
    })

  test('gets one question for one confirmation', async ({ page }) => {
    await press(page, 'Greedy').click()
    const edit = page.getByRole('menuitem', { name: /^Edit/ })
    await expect(edit).toBeVisible()
    await clickIsOver(page)
    await edit.click()
    await expect(edit).toBeVisible()
    await edit.click()
    await expect(answered(page)).toHaveText('["edit","rejected"]')
    await expect(edit).toBeHidden()
  })

  test('gets none once five seconds have passed', async ({ page }) => {
    await press(page, 'Late').click()
    await answerWithoutLooking(page, () => confirm(page, 'Pier 8'))
    await expect(answered(page)).toHaveText(`"${REFUSED}"`)
    await expect(pier(page)).toBeHidden()
  })

  test('opens no address on the strength of a confirmation', async ({ page, context }) => {
    await press(page, 'Then opens').click()
    await confirm(page, 'Pier 8')
    await expect(answered(page)).toHaveText(`"${REFUSED}"`)
    expect(context.pages()).toHaveLength(1)
  })

  test('a confirmation is worth nothing to another drawing of the same app', async ({ page }) => {
    await inside(page, 'Other drawing').getByRole('button', { name: 'Same key' }).click()
    await expect(answered(page, 'Other drawing')).toContainText('more than one field')
    await press(page, 'Pass on').click()
    await confirm(page, 'Pier 8')
    await expect(answered(page, 'Other drawing')).toHaveText(`"${REFUSED}"`)
    await expect(pier(page)).toBeHidden()
  })

  test('a button of the page may ask in the drawing, the page by itself may not', async ({ page }) => {
    await clickIsOver(page)
    await page.getByRole('button', { name: 'Ask in the drawing' }).click()
    await expect(pier(page)).toBeVisible()
    await pier(page).getByRole('button', { name: 'Cancel' }).click()
    await expect(answered(page)).toHaveText('null')

    await answerWithoutLooking(page, () => press(page, 'By itself').click())
    await expect(answered(page)).toHaveText(`"${REFUSED}"`)
    await expect(pier(page)).toBeHidden()
  })
})

test.describe('an open letter', () => {
  const letter = (page: Page) => inside(page, 'Letter').getByRole('textbox', { name: 'Letter' })

  test.beforeEach(async ({ page }) => {
    await tellsWithoutLooking(page)
    await enter(page)
    await page.goto('/apps/easel/letter')
    await letter(page).click()
  })

  test('a command chosen in the search asks', async ({ page }) => {
    await page.keyboard.type('Dear ')
    await clickIsOver(page)
    await page.keyboard.press('ControlOrMeta+k')
    await page.keyboard.type('Insert a name')
    await page.getByRole('option', { name: 'Insert a name', exact: true }).click()
    const dialog = page.getByRole('dialog', { name: 'Who is it for?' })
    await dialog.getByRole('textbox', { name: 'Name' }).fill('Lea')
    await dialog.getByRole('button', { name: 'Write' }).click()
    await expect(letter(page)).toHaveText('Dear Lea')
  })

  test('the way back asks before unsaved words are lost', async ({ page }) => {
    await page.keyboard.type('Dear Lea, torn')
    await clickIsOver(page)
    await page.getByRole('banner').getByRole('button', { name: 'All drawings' }).click()
    const dialog = page.getByRole('dialog', { name: 'Leave without saving?' })
    await dialog.getByRole('button', { name: 'Cancel' }).click()
    await expect(letter(page)).toHaveText('Dear Lea, torn')

    await clickIsOver(page)
    await page.getByRole('banner').getByRole('button', { name: 'All drawings' }).click()
    await dialog.getByRole('button', { name: 'Leave' }).click()
    await expect(page.getByRole('heading', { name: 'Easel' })).toBeVisible()
  })
})
