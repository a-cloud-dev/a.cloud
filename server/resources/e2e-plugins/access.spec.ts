import { expect, test } from '@playwright/test'
import { enter } from './shell.ts'

test.beforeEach(({ page }) => enter(page))

for (const width of [1100, 390]) {
  test(`an app shares with people and groups as Files does, on ${width} pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await page.goto('/apps/easel/shared')
    const dialog = page.getByRole('dialog', { name: 'Share the harbour' })
    const list = dialog.getByRole('region', { name: 'People with access' })
    await expect(list.getByRole('listitem')).toHaveCount(2)
    await dialog.getByRole('combobox', { name: 'Add people or groups' }).fill('nor')
    await expect(dialog.getByRole('option')).toHaveText([/Lea Nordmann/, /North quay/])
    const [frame, role] = [await dialog.boundingBox(), await dialog.getByRole('button', { name: 'Role: Can read' }).boundingBox()]
    expect((role?.x ?? width) + (role?.width ?? 0)).toBeLessThan((frame?.x ?? 0) + (frame?.width ?? 0))
    await dialog.getByRole('button', { name: 'Role: Can read' }).click()
    await page.getByRole('menuitem', { name: 'Can change' }).click()
    await dialog.getByRole('option', { name: /North quay/ }).getByRole('button').click()
    await expect(list.getByRole('button', { name: 'Role of North quay: Can change' })).toBeVisible()
    await expect(dialog.getByRole('combobox')).toHaveValue('')

    await list.getByRole('button', { name: 'Role of Pia Nord: Can read' }).click()
    await page.getByRole('menuitem', { name: 'Remove access' }).click()
    await expect(list.getByRole('listitem')).toHaveCount(2)
    expect(await dialog.evaluate((one) => one.scrollWidth - one.clientWidth)).toBe(0)
  })
}

test('the field of a list of people takes the keyboard when it is to, also when it arrives after the dialog', async ({ page }) => {
  let release: () => void = () => undefined
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route(/\/access-[^/]*\.js/, async (route) => {
    await held
    await route.continue()
  })
  await page.goto('/apps/easel/shared')
  const dialog = page.getByRole('dialog', { name: 'Share the harbour' })
  await expect(dialog).toBeVisible()
  release()
  await expect(dialog.getByRole('combobox', { name: 'Add people or groups' })).toBeFocused()
})

test('a long label runs over the role, and the dialog keeps its height', async ({ page, baseURL }) => {
  await page.setViewportSize({ width: 390, height: 800 })
  await page.context().addCookies([{ name: 'acloud.locale', value: 'de', url: baseURL ?? '' }])
  await page.evaluate(() => localStorage.setItem('acloud.locale', 'de'))
  await page.goto('/apps/easel/shared')
  const dialog = page.getByRole('dialog', { name: 'Share the harbour' })
  const label = dialog.getByText('Personen oder Gruppen hinzufügen')
  const field = dialog.getByRole('combobox')
  await expect(label).toBeVisible()
  const before = [await label.boundingBox(), await field.boundingBox()].map((box) => box?.height)
  await field.fill('x')
  await expect(dialog.getByRole('button', { name: 'Can read' }).first()).toBeVisible()
  expect([await label.boundingBox(), await field.boundingBox()].map((box) => box?.height)).toEqual(before)
  expect(await dialog.evaluate((one) => one.scrollWidth - one.clientWidth)).toBe(0)
})

test('a list without roles says who has access while nobody is named', async ({ page }) => {
  await page.goto('/apps/easel/shared')
  await expect(page.getByRole('dialog', { name: 'Share the harbour' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page.getByText('Everybody can see this')).toBeVisible()
  await page.getByRole('combobox', { name: 'Add people or groups' }).fill('pia')
  await page.getByRole('option', { name: /Pia Nord/ }).getByRole('button').click()
  await expect(page.getByRole('region', { name: 'Can see' }).getByRole('listitem')).toHaveText([/Pia Nord/])
  await page.getByRole('button', { name: 'Remove access of Pia Nord' }).click()
  await expect(page.getByText('Everybody can see this')).toBeVisible()
})
