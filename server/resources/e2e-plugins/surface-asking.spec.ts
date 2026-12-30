import { expect, test, type Page } from '@playwright/test'
import { nextStop } from './keys.ts'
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

test('of two surfaces side by side the one that is clicked gets its menu, also after the cloud gave the other one the focus', async ({ page }) => {
  await ready(page)
  await press(page, 'Menu').click()
  await page.getByRole('menuitem', { name: 'Edit' }).click()
  await expect(answered(page)).toHaveText('"edit"')
  await expect(page.locator('iframe[title="Drawing"]')).toBeFocused()
  await nextStop(page)
  await expect(press(page, 'Emoji')).toBeFocused()

  const other = page.frameLocator('iframe[title="Other drawing"]')
  await other.getByRole('button', { name: 'Menu', exact: true }).click()
  await expect(menu(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(other.locator('output')).toHaveText('null')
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
  await expect(answered(page)).toHaveText('{"values":{"title":"Tea at the pier","allDay":true,"day":"","guests":3,"colour":"red"},"changed":["title","allDay","guests","colour"]}')
  await expect(dialog).toBeHidden()

  await press(page, 'Dialog').click()
  await dialog.getByRole('button', { name: 'Cancel' }).click()
  await expect(answered(page)).toHaveText('null')
})

test('a dialog with tabs takes lengths, mixed values, a suggestion and a colour, by the keyboard too', async ({ page }) => {
  await ready(page)
  await press(page, 'Same key').click()
  await expect(answered(page)).toContainText('more than one field of this dialog is called top, left')

  await press(page, 'Page').click()
  const dialog = page.getByRole('dialog', { name: 'Page' })
  const width = dialog.getByRole('spinbutton', { name: 'Width' })
  await expect(width).toBeFocused()
  await expect(dialog.getByRole('spinbutton', { name: 'Height' })).toHaveAttribute('placeholder', 'Different values')
  await expect(dialog.getByRole('checkbox', { name: 'Even pages differ' })).toBeChecked({ indeterminate: true })
  await width.fill('8.5 in')
  await width.press('Tab')
  await expect(width).toHaveValue('215.9')

  const font = dialog.getByRole('combobox', { name: 'Font' })
  await font.fill('car')
  await font.press('ArrowDown')
  await font.press('Enter')
  await expect(font).toHaveValue('Carlito')
  await font.press('ArrowDown')
  await expect(page.getByRole('listbox')).toBeVisible()
  await font.press('Escape')
  await expect(page.getByRole('listbox')).toBeHidden()
  await expect(dialog).toBeVisible()

  await dialog.getByRole('button', { name: 'Choose colour: Fill' }).click()
  await page.getByRole('button', { name: 'No fill' }).click()
  await width.press('Enter')
  await expect(dialog.getByRole('tab', { name: 'Margins' })).toHaveAttribute('aria-selected', 'true')
  const top = dialog.getByRole('spinbutton', { name: 'Top' })
  await expect(top).toBeFocused()
  await expect(dialog.getByRole('alert')).toHaveText('Please fill in this field.')
  await top.fill('2.5 cm')
  await top.press('Enter')
  await expect(answered(page)).toHaveText('{"values":{"width":215.9,"height":null,"fill":"","font":"Carlito","even":null,"top":25,"left":20},"changed":["width","fill","font","top"]}')
  await expect(dialog).toBeHidden()

  await press(page, 'Page').click()
  await expect(width).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(answered(page)).toHaveText('null')
  await expect(page.locator('iframe[title="Drawing"]')).toBeFocused()
  await nextStop(page)
  await expect(press(page, 'Split')).toBeFocused()
})

test('a choice can ask on with a dialog, and a field focused after a choice keeps the keyboard', async ({ page }) => {
  await ready(page)
  await press(page, 'Rename').click()
  await page.getByRole('menuitem', { name: 'Edit' }).click()
  await expect(inside(page).getByRole('textbox', { name: 'Name' })).toBeFocused()
  await page.waitForTimeout(500)
  await expect(inside(page).getByRole('textbox', { name: 'Name' })).toBeFocused()
  await press(page, 'Then').click()
  await page.getByRole('menuitem', { name: 'Edit' }).click()
  await expect(page.getByRole('dialog', { name: 'New appointment' })).toBeVisible()
})

test('a dialog asks for a password under lines to read, and says what went wrong', async ({ page }) => {
  await ready(page)
  await press(page, 'Locked').click()
  const dialog = page.getByRole('dialog', { name: 'Open Contract.pdf' })
  const secret = dialog.getByLabel('Password of the file')
  await expect(dialog.getByRole('alert')).toHaveText('This password does not open the file')
  await expect(dialog.getByText('3.4 MB')).toBeVisible()
  await expect(dialog.getByText('From Easel')).toBeVisible()
  await expect(secret).toBeFocused()
  await expect(secret).toHaveAttribute('type', 'password')
  await page.keyboard.type('rope and tide')
  await page.keyboard.press('Tab')
  await dialog.getByLabel('Scale').fill('1.5')
  await page.keyboard.press('ArrowUp')
  await expect(dialog.getByLabel('Scale')).toHaveValue('2.5')
  await page.keyboard.press('Enter')
  await expect(answered(page)).toHaveText('{"values":{"secret":"rope and tide","zoom":2.5},"changed":["zoom"]}')
})

test('a dialog shows what belongs to the choice, and keeps its width', async ({ page }) => {
  await ready(page)
  await press(page, 'Astray').click()
  await expect(answered(page)).toContainText('no field of this dialog decides when pages is shown')
  await press(page, 'Split').click()
  const dialog = page.getByRole('dialog', { name: 'Split the document' })
  await expect(dialog.getByRole('spinbutton', { name: 'Pages per file' })).toBeVisible()
  await expect(dialog.getByRole('spinbutton', { name: 'Largest size' })).toHaveCount(0)
  const before = await dialog.boundingBox()
  await dialog.getByRole('button', { name: 'After a number of pages' }).click()
  await page.getByRole('menuitem', { name: 'By size' }).click()
  await expect(dialog.getByRole('spinbutton', { name: 'Pages per file' })).toHaveCount(0)
  const after = await dialog.boundingBox()
  expect([after?.x, after?.width]).toEqual([before?.x, before?.width])
  await dialog.getByRole('spinbutton', { name: 'Largest size' }).fill('20')
  await dialog.getByRole('button', { name: 'Split', exact: true }).click()
  await expect(answered(page)).toHaveText('{"values":{"how":"size","most":20},"changed":["how","most"]}')
})

for (const width of [1440, 390])
  test(`a word without an end breaks in a dialog and leaves the buttons in view, on ${width} pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await ready(page)
    await press(page, 'Long').click()
    const dialog = page.getByRole('dialog')
    await expect(dialog).toBeVisible()
    const box = await dialog.boundingBox()
    expect(await dialog.evaluate((one) => one.scrollWidth - one.clientWidth)).toBe(0)
    for (const name of ['Cancel', 'Open']) {
      const button = await dialog.getByRole('button', { name, exact: true }).boundingBox()
      expect((button?.x ?? width) + (button?.width ?? 0)).toBeLessThanOrEqual((box?.x ?? 0) + (box?.width ?? 0))
    }
    await dialog.getByRole('button', { name: 'Open', exact: true }).click()
    await expect(answered(page)).toHaveText('{"values":{"keep":false},"changed":[]}')
  })

test.describe('with a finger', () => {
  test.use({ hasTouch: true })
  test.skip(({ browserName }) => browserName !== 'chromium', 'only Chromium lets a test hold a finger down')

  async function finger(page: Page) {
    const row = inside(page).getByText('Row')
    const box = await row.boundingBox()
    const at = { x: (box?.x ?? 0) + 60, y: (box?.y ?? 0) + 30 }
    const touches = await page.context().newCDPSession(page)
    return {
      row,
      at,
      down: () => touches.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at] }),
      move: (y: number) => touches.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: at.x, y: at.y + y }] }),
      up: () => touches.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }),
    }
  }

  test('a long press opens the menu once the finger is lifted, and nothing else does', async ({ page }) => {
    await ready(page)
    await page.waitForTimeout(1000)
    const { row, at, down, move, up } = await finger(page)
    await expect(row).toHaveText('Row')

    await down()
    await expect(row).toHaveAttribute('data-held')
    await expect(menu(page)).toBeHidden()
    await up()
    await expect(menu(page)).toBeVisible()
    await expect(row).not.toHaveAttribute('data-held')
    const shown = await menu(page).boundingBox()
    expect(Math.abs((shown?.x ?? 0) - at.x)).toBeLessThanOrEqual(8)
    expect(Math.abs((shown?.y ?? 0) - at.y)).toBeLessThanOrEqual(8)
    await expect(page.getByRole('menuitem', { name: 'Edit' })).toHaveText('EditE')
    await page.getByRole('menuitem', { name: 'Delete' }).tap()
    await expect(answered(page)).toHaveText('"remove"')

    await down()
    await page.waitForTimeout(150)
    await up()
    await expect(answered(page)).toHaveText('"clicked"')
    await expect(menu(page)).toBeHidden()

    await down()
    await move(40)
    await page.waitForTimeout(700)
    await up()
    await expect(row).not.toHaveAttribute('data-held')
    await expect(menu(page)).toBeHidden()
  })
})

test('an entry copies the link of an address in the press itself', async ({ page, context, browserName }) => {
  test.skip(browserName !== 'chromium', 'only Chromium lets a test read the clipboard')
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await ready(page)
  await press(page, 'Menu').click()
  await page.getByRole('menuitem', { name: 'Copy link' }).click()
  await expect(page.getByText('Link copied')).toBeVisible()
  await expect(answered(page)).toHaveText('"link"')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/^http.*\/letters\/7$/)
})

test('the first click into a surface opens its menu, also where the app keeps the mouse button to itself', async ({ page }) => {
  await ready(page)
  await press(page, 'Menu').evaluate((button) => button.addEventListener('mousedown', (event) => event.preventDefault()))
  await page.getByRole('button', { name: 'Search' }).first().focus()
  await press(page, 'Menu').click()
  await expect(menu(page)).toBeVisible()
})
