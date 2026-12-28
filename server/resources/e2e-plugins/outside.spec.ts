import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const LETTERS = 300

const start = async (page: Page, shape: string) => {
  await enter(page)
  await page.goto(`/apps/easel/outside?shape=${shape}`)
}

const type = (page: Page, thenPress: boolean) =>
  page.getByRole('textbox', { name: 'Note' }).evaluate(
    (field, { letters, presses }) => {
      if (!(field instanceof HTMLInputElement)) return
      field.focus()
      for (let at = 0; at < letters; at += 1) document.execCommand('insertText', false, 'x')
      if (presses) [...document.querySelectorAll('button')].find((button) => button.textContent === 'Send')?.click()
    },
    { letters: LETTERS, presses: thenPress },
  )

test('a subject of 600 letters and a link that is too long do not stop the page', async ({ page }) => {
  await start(page, 'mail')
  await expect(page.getByRole('listitem').filter({ hasText: 'Subject very very' })).toContainText('…')
  await expect(page.getByText('The plan')).toBeVisible()
  await expect(page.getByRole('link', { name: 'The plan' })).toHaveCount(0)
  await expect(page.getByText('Tides')).toBeVisible()
})

test('a table longer than its limit shows the first rows and says that there are more', async ({ page }) => {
  await start(page, 'ships')
  await expect(page.getByText('Ship 1', { exact: true })).toBeVisible()
  await expect(page.getByText('The first 2,000 of 2,100 are shown.')).toBeAttached()
})

test('three hundred letters at once arrive whole and the page lives', async ({ page }) => {
  await start(page, 'typing')
  await type(page, false)
  await expect(page.getByText(`Heard ${LETTERS}, sent 0`)).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Note' })).toHaveValue('x'.repeat(LETTERS))
})

test('a press right after the last letter comes after all of them', async ({ page }) => {
  await start(page, 'typing')
  await type(page, true)
  await expect(page.getByText(`Heard ${LETTERS}, sent ${LETTERS}`)).toBeVisible()
})
