import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const row = (page: Page, title: string) => page.getByRole('row').filter({ has: page.getByRole('link', { name: title, exact: true }) })
const cell = (page: Page, title: string, name: string) => row(page, title).getByRole('button', { name, exact: true })
const told = (page: Page, words: string) => expect(page.getByText(`Told: ${words}`, { exact: true })).toBeAttached()

async function open(page: Page) {
  await enter(page)
  await page.goto('/apps/easel/tasks')
  await expect(cell(page, 'Task 1', 'Status: Open, change')).toBeVisible()
}

for (const isFinger of [false, true])
  test.describe(isFinger ? 'with a finger' : 'with a mouse', () => {
    test.use(isFinger ? { hasTouch: true, viewport: { width: 375, height: 740 } } : { viewport: { width: 1200, height: 800 } })

    test('a status is chosen where it stands, among 200 rows, and the row stays closed', async ({ page }) => {
      await open(page)
      const status = cell(page, 'Task 2', 'Status: Open, change')
      await (isFinger ? status.tap() : status.click())
      const wanted = page.getByRole('menuitemcheckbox', { name: 'In progress' })
      await (isFinger ? wanted.tap() : wanted.click())
      await told(page, '1 state doing')
      await expect(cell(page, 'Task 2', 'Status: In progress, change')).toBeFocused()
      await expect(cell(page, 'Task 3', 'Status: Open, change')).toBeVisible()
      await expect(page).toHaveURL(/\/tasks$/)
    })

    test('a day is picked and taken away', async ({ page }) => {
      await open(page)
      const day = row(page, 'Task 1').getByRole('button', { name: /^Due: / })
      await (isFinger ? day.tap() : day.click())
      const other = page.getByRole('button', { name: /January 12/ })
      await (isFinger ? other.tap() : other.click())
      await told(page, '0 due 2027-01-12')
      await (isFinger ? day.tap() : day.click())
      const none = page.getByRole('button', { name: 'No day' })
      await (isFinger ? none.tap() : none.click())
      await told(page, '0 due ')
      await expect(cell(page, 'Task 1', 'Due: empty, change')).toBeFocused()
    })
  })

test('everything works from the keyboard', async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 800 })
  await open(page)
  await cell(page, 'Task 1', 'Status: Open, change').focus()
  await page.keyboard.press('ArrowDown')
  await expect(cell(page, 'Task 2', 'Status: Open, change')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('menu')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(cell(page, 'Task 2', 'Status: Open, change')).toBeFocused()
  await told(page, 'nothing')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('menuitemcheckbox', { name: 'Open' })).toBeFocused()
  for (const name of ['In progress', 'Done']) {
    await page.keyboard.press('ArrowDown')
    await expect(page.getByRole('menuitemcheckbox', { name })).toBeFocused()
  }
  await page.keyboard.press('Enter')
  await told(page, '1 state done')

  await cell(page, 'Task 2', 'Person: Cem Aydin, change').focus()
  await page.keyboard.press('Enter')
  await expect(page.getByPlaceholder('Search')).toBeFocused()
  await page.keyboard.type('lund')
  await page.keyboard.press('Enter')
  await told(page, '1 person Mara Lund')
  await expect(cell(page, 'Task 2', 'Person: Mara Lund, change')).toBeFocused()

  await row(page, 'Task 1').getByRole('button', { name: /^Due: .*9.*, change$/ }).focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('button', { name: /January 9/ })).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('Enter')
  await told(page, '0 due 2027-01-10')
})

test('the choices travel once and not with every row', async ({ page }) => {
  await open(page)
  await cell(page, 'Task 1', 'Person: Anna Weber, change').click()
  await expect(page.getByRole('option')).toHaveCount(12)
  await expect(page.getByRole('row')).not.toHaveCount(201)
})

test('a button stands on the lower edge beside a field with a label', async ({ page }) => {
  await open(page)
  const [field, button] = [await page.getByRole('textbox', { name: 'New task' }).boundingBox(), await page.getByRole('button', { name: 'Add', exact: true }).boundingBox()]
  if (!field || !button) throw new Error('nothing to measure')
  expect(Math.abs(field.y + field.height - button.y - button.height)).toBeLessThanOrEqual(1)
})
