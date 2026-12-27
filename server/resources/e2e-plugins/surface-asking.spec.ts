import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'

test.beforeEach(async ({ page }) => {
  await enter(page)
  await page.goto('/apps/easel/asking')
})

const inside = (page: Page) => page.frameLocator('iframe[title="Drawing"]')
const press = (page: Page, name: string) => inside(page).getByRole('button', { name, exact: true })
const answered = (page: Page) => inside(page).locator('output')
const menu = (page: Page) => page.getByRole('menu', { name: 'Appointment' })

const ready = (page: Page) => expect(answered(page)).toHaveText('"only right after a click or key press in the surface"')

test('a surface gets the menu of the cloud, at the pointer', async ({ page }) => {
  await ready(page)
  const board = inside(page).getByText('Board')
  await board.click({ button: 'right', position: { x: 120, y: 60 } })
  await expect(menu(page)).toBeVisible()
  const [shown, under] = [await menu(page).boundingBox(), await board.boundingBox()]
  expect(Math.abs((shown?.x ?? 0) - ((under?.x ?? 0) + 120))).toBeLessThanOrEqual(8)
  expect(Math.abs((shown?.y ?? 0) - ((under?.y ?? 0) + 60))).toBeLessThanOrEqual(8)
  await expect(page.getByRole('menuitemcheckbox', { name: 'Today' })).toBeChecked()
  await page.getByRole('menuitem', { name: 'Delete' }).click()
  await expect(answered(page)).toHaveText('"remove"')
  await expect(menu(page)).toBeHidden()
})

test('the menu works from the keyboard and gives the focus back', async ({ page }) => {
  await ready(page)
  await press(page, 'Menu').focus()
  await page.keyboard.press('Enter')
  await expect(menu(page)).toBeVisible()
  await expect(page.getByRole('menuitem', { name: 'Edit' })).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('menuitemcheckbox', { name: 'Today' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(answered(page)).toHaveText('"today"')
  await expect(press(page, 'Menu')).toBeFocused()

  await page.keyboard.press('Enter')
  await expect(menu(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(answered(page)).toHaveText('null')
  await expect(press(page, 'Menu')).toBeFocused()
})

test('a press elsewhere closes the menu, one menu at a time, never outside the window', async ({ page }) => {
  await ready(page)
  await press(page, 'Menu').click()
  await expect(menu(page)).toBeVisible()
  await inside(page).getByText('Board').click()
  await expect(menu(page)).toBeHidden()
  await expect(answered(page)).toHaveText('null')

  await press(page, 'Twice').click()
  await expect(menu(page)).toHaveCount(1)
  await page.getByRole('menuitem', { name: 'Edit' }).click()
  await expect(answered(page)).toHaveText('[null,"edit"]')

  await press(page, 'Far away').click()
  const shown = await menu(page).boundingBox()
  const frame = await page.locator('iframe[title="Drawing"]').boundingBox()
  expect(shown?.x ?? -1).toBeGreaterThanOrEqual(0)
  expect(shown?.y ?? -1).toBeGreaterThanOrEqual(frame?.y ?? 0)
  expect((shown?.y ?? 0) + (shown?.height ?? 0)).toBeLessThanOrEqual(page.viewportSize()?.height ?? 0)
})

test('nothing opens while a dialog of the cloud is open', async ({ page }) => {
  await ready(page)
  await press(page, 'Later').click()
  await page.keyboard.press('ControlOrMeta+k')
  await expect(page.getByRole('dialog')).toBeVisible()
  await expect(answered(page)).toHaveText('null')
  await expect(menu(page)).toBeHidden()
})

test('a surface asks with the dialog of the cloud and gets typed values', async ({ page }) => {
  await ready(page)
  await press(page, 'Dialog').click()
  const dialog = page.getByRole('dialog', { name: 'New appointment' })
  await expect(dialog).toContainText('From Easel')
  await dialog.getByRole('button', { name: 'Save' }).click()
  await expect(dialog).toBeVisible()
  await dialog.getByRole('textbox', { name: 'Title' }).fill('Tea at the pier')
  await dialog.getByRole('checkbox', { name: 'All day' }).check()
  await dialog.getByRole('spinbutton', { name: 'Guests' }).fill('3')
  await dialog.getByRole('button', { name: 'Green' }).click()
  await page.getByRole('menuitem', { name: 'Red' }).click()
  await dialog.getByRole('textbox', { name: 'Title' }).press('Enter')
  await expect(answered(page)).toHaveText('{"title":"Tea at the pier","allDay":true,"day":"","guests":3,"colour":"red"}')
  await expect(dialog).toBeHidden()

  await press(page, 'Dialog').click()
  await dialog.getByRole('button', { name: 'Cancel' }).click()
  await expect(answered(page)).toHaveText('null')
})

test('a choice can ask on with a dialog, and a field focused after a choice keeps the keyboard', async ({ page }) => {
  await press(page, 'Rename').click()
  await page.getByRole('menuitem', { name: 'Edit' }).click()
  await expect(inside(page).getByRole('textbox', { name: 'Name' })).toBeFocused()
  await page.waitForTimeout(500)
  await expect(inside(page).getByRole('textbox', { name: 'Name' })).toBeFocused()
  await press(page, 'Then').click()
  await page.getByRole('menuitem', { name: 'Edit' }).click()
  await expect(page.getByRole('dialog', { name: 'New appointment' })).toBeVisible()
})
