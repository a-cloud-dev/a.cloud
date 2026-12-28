import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const start = async (page: Page, width: number, address = 'labels') => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto(`/apps/easel/${address}`)
  await page.getByRole('button', { name: 'Labels' }).click()
  await expect(page.getByRole('combobox', { name: 'Find or create' })).toBeFocused()
}

const option = (page: Page, name: string) => page.getByRole('option', { name, exact: true })

for (const width of [1200, 375])
  test(`a label is found or made without leaving the field, on ${width} pixels`, async ({ page }) => {
    await start(page, width)
    await expect(option(page, 'Pilots')).toHaveAttribute('aria-selected', 'true')
    await page.keyboard.type('bert')
    await expect(page.getByRole('option')).toHaveText(['Berths', 'Create “bert”'])
    await page.keyboard.press('Enter')
    await expect(page.getByText('Chosen: pilots, berths')).toBeVisible()
    await page.keyboard.type(' North quay ')
    await expect(page.getByRole('option')).toHaveText(['Create “North quay”'])
    await page.keyboard.press('Enter')
    await expect(page.getByText('Chosen: pilots, berths, north quay')).toBeVisible()
    await expect(option(page, 'North quay')).toHaveAttribute('aria-selected', 'true')
    await expect(page.getByRole('combobox', { name: 'Find or create' })).toHaveValue('')
    await page.keyboard.press('Escape')
    await expect(page.getByRole('option')).toHaveCount(0)
    await expect(page.getByRole('button', { name: 'Labels' })).toBeFocused()
  })

test('a name that is there already is not offered as a new one, however it is written', async ({ page }) => {
  await start(page, 1200)
  await page.keyboard.type('harbour DUES')
  await expect(page.getByRole('option')).toHaveText(['Harbour dues'])
  await page.keyboard.press('Backspace')
  await expect(page.getByRole('option')).toHaveCount(2)
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Chosen: pilots, harbour due', { exact: true })).toBeVisible()
})

test('choices without new ones open as before', async ({ page }) => {
  await start(page, 1200)
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Also' }).click()
  await expect(page.getByRole('option')).toHaveText(['Berths', 'Pilots', 'Harbour dues'])
  await expect(page.getByRole('combobox', { name: 'Find or create' })).toHaveCount(0)
})

test('the arrows keep the marked entry of a long list in sight', async ({ page }) => {
  await start(page, 1200, 'labels?many')
  for (let press = 0; press < 20; press += 1) await page.keyboard.press('ArrowDown')
  await expect(option(page, 'Quay 21')).toBeInViewport({ ratio: 1 })
  await page.keyboard.press('Enter')
  await expect(page.getByText('Chosen: pilots, quay 21')).toBeVisible()
})

test('Enter that ends a composed sign neither chooses nor makes a label', async ({ page }) => {
  await start(page, 1200)
  const field = page.getByRole('combobox', { name: 'Find or create' })
  await field.fill('港')
  await field.dispatchEvent('keydown', { key: 'Enter', isComposing: true })
  await expect(field).toHaveValue('港')
  await expect(page.getByText('Chosen: pilots', { exact: true })).toBeVisible()
  await field.press('Enter')
  await expect(page.getByText('Chosen: pilots, 港', { exact: true })).toBeVisible()
})
