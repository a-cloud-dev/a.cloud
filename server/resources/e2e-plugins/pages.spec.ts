import { expect, test } from '@playwright/test'
import { enter, requestLog, watchGaps } from './shell.ts'

test.beforeEach(async ({ page }) => {
  await enter(page)
})

test('notes: list, validation error, new note, caret and deep link', async ({ page }) => {
  await page.goto('/apps/notes')
  await expect(page.getByRole('heading', { name: 'Notes', level: 1 })).toBeVisible()
  await expect(page.getByRole('banner').getByRole('link', { name: 'Notes' })).toBeVisible()
  await page.getByRole('button', { name: 'Add' }).click()
  await expect(page.getByRole('alert')).toHaveText('Enter a title.')
  const title = page.getByLabel('Title')
  await title.pressSequentially('Helloworld')
  for (let step = 0; step < 5; step++) await title.press('ArrowLeft')
  await title.pressSequentially(' big ')
  await expect(title).toHaveValue('Hello big world')
  await title.press('Enter')
  await expect(page.getByRole('link', { name: 'Hello big world' })).toHaveAttribute('href', '/apps/notes/3')
  await expect(title).toHaveValue('')
  await page.reload()
  await expect(page.getByRole('link', { name: 'Hello big world' })).toBeVisible()
})

test('editor: select, checkbox, dialog, save, back', async ({ page }) => {
  await page.goto('/apps/showcase/1')
  await page.getByLabel('Title').fill('Offsite in May')
  await page.getByRole('button', { name: 'Kind' }).click()
  await page.getByRole('menuitem', { name: 'Idea' }).or(page.getByRole('option', { name: 'Idea' })).or(page.getByRole('menuitemradio', { name: 'Idea' })).click()
  await expect(page.getByRole('button', { name: 'Kind' })).toContainText('Idea')
  await page.getByLabel('Done').check()
  await page.getByRole('button', { name: 'Delete' }).click()
  await expect(page.getByRole('dialog', { name: 'Delete this note?' })).toContainText('From Showcase')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('heading', { name: 'Offsite in May', level: 1 })).toBeVisible()
  await expect(page.getByLabel('Done')).toBeChecked()
  await page.getByRole('link', { name: 'Open the board' }).click()
  await expect(page.getByRole('heading', { name: 'Board', level: 1 })).toBeVisible()
  await page.goBack()
  await expect(page).toHaveURL(/\/apps\/showcase\/1$/)
  await expect(page.getByRole('heading', { name: 'Offsite in May', level: 1 })).toBeVisible()
})

test('board: keyboard only and pointer move reach the server', async ({ page }) => {
  await page.goto('/apps/showcase/board?cards=300')
  const todo = page.getByRole('list', { name: 'To do' })
  const doing = page.getByRole('list', { name: 'In progress' })
  await expect(page.getByRole('heading', { name: 'To do', exact: true }).locator('..')).toContainText('75')
  expect(await todo.getByRole('listitem').count()).toBeLessThan(40)
  const card = page.getByRole('button', { name: /^Card 1:/ })
  await card.focus()
  await page.keyboard.press('Space')
  await page.keyboard.press('ArrowRight')
  await expect(page.getByRole('status')).toContainText('In progress, position 1')
  await page.keyboard.press('Space')
  await expect(doing.getByRole('listitem').first()).toContainText('Card 1:')
  await expect(card).toBeFocused()
  await expect(page.getByText('1 moves')).toBeVisible()
  await page.getByRole('button', { name: /^Card 5:/ }).dragTo(doing.getByRole('listitem').nth(1), { targetPosition: { x: 20, y: 5 } })
  await expect(doing.getByRole('listitem').nth(1)).toContainText('Card 5:')
  await expect(page.getByText('2 moves')).toBeVisible()
  await page.reload()
  await expect(doing.getByRole('listitem').nth(0)).toContainText('Card 1:')
  await expect(doing.getByRole('listitem').nth(1)).toContainText('Card 5:')
  await page.getByRole('button', { name: /^Card 1:/ }).focus()
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('button', { name: /^Card 5:/ })).toBeFocused()
})

for (const [id, label] of [
  ['unknown', 'an element outside the contract'],
  ['tampered', 'a bundle that is not the pinned one'],
  ['flood', 'a message flood'],
]) {
  test(`${label} ends in the error card`, async ({ page }) => {
    await page.goto(`/apps/${id}`)
    await expect(page.getByRole('alert')).toContainText('This app page stopped', { timeout: 20_000 })
    await expect(page.locator('iframe')).toHaveCount(0)
    await expect(page.getByRole('button', { name: 'Load again' })).toBeVisible()
  })
}

for (const [id, label] of [
  ['loop', 'an endless loop'],
  ['memory', 'unbounded memory growth'],
  ['visits', 'a thousand visits'],
  ['escape', 'a visit to a core route'],
]) {
  test(`${label} is stopped and the shell stays usable`, async ({ page }) => {
    await page.goto(`/apps/${id}`)
    await page.getByRole('button', { name: 'Start' }).click()
    const started = Date.now()
    const asked = await page.evaluate(
      () =>
        new Promise<number>((resolve) => {
          const at = performance.now()
          setTimeout(() => resolve(performance.now() - at), 100)
        }),
    )
    console.log(`SHELL ${id} 100 ms timer took ${asked.toFixed(0)} ms`)
    expect(asked).toBeLessThan(1000)
    await expect(page.getByRole('alert')).toContainText('This app page stopped', { timeout: 20_000 })
    console.log(`SHELL ${id} stopped after ${Date.now() - started} ms`)
    await expect(page.locator('iframe')).toHaveCount(0)
    const log = await requestLog(page)
    expect(log.filter((line) => line.startsWith('POST /apps/')).length).toBeLessThanOrEqual(20)
    expect(log.filter((line) => line.includes('settings'))).toEqual([])
  })
}

test('a dialog the plugin keeps open can still be closed by the person', async ({ page }) => {
  await page.goto('/apps/trap')
  await expect(page.getByRole('dialog', { name: 'You cannot leave' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.waitForTimeout(500)
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('a worker flooding its own launcher is cut off and the shell stays usable', async ({ page }) => {
  await page.goto('/apps/noise')
  await page.getByRole('button', { name: 'Start' }).click()
  await watchGaps(page)
  await page.waitForTimeout(3000)
  const gap = await page.evaluate<number>('window.gaps.max')
  console.log(`SHELL noise ${test.info().project.name} longest frame gap ${Math.round(gap)} ms`)
  expect(gap).toBeLessThan(1000)
})

test('the shell shows the name, icon and navigation the plugin declares', async ({ page }) => {
  await page.goto('/apps/showcase/board')
  await expect(page.getByRole('banner').getByRole('link', { name: 'Showcase' })).toBeVisible()
  const board = page.getByRole('link', { name: 'Board', exact: true })
  await expect(board).toHaveAttribute('aria-current', 'page')
  await page.getByRole('link', { name: 'First note', exact: true }).click()
  await expect(page).toHaveURL(/\/apps\/showcase\/1$/)
  await expect(page.getByRole('link', { name: 'First note', exact: true })).toHaveAttribute('aria-current', 'page')
  await expect(board).not.toHaveAttribute('aria-current', 'page')
})

test('board: cards outside the view are reached by keyboard and accept a drop', async ({ page }) => {
  await page.goto('/apps/showcase/board?cards=1000')
  const todo = page.getByRole('list', { name: 'To do' })
  await page.getByRole('button', { name: /^Card 1:/ }).focus()
  for (let step = 0; step < 30; step++) await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('button', { name: /^Card 121:/ })).toBeFocused()
  await page.keyboard.press('Space')
  await expect(page.getByRole('status')).toContainText('To do, position 31')
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('Space')
  await expect(page.getByRole('button', { name: /^Card 121:/ })).toBeFocused()
  const box = await page.getByRole('list', { name: 'Review' }).locator('..').boundingBox()
  if (!box) throw new Error('the column has no box')
  await page.getByRole('button', { name: /^Card 121:/ }).hover()
  await page.mouse.down()
  await page.mouse.move(box.x + box.width / 2, box.y + box.height - 10, { steps: 10 })
  await page.waitForTimeout(1500)
  await page.mouse.move(box.x + box.width / 2, box.y + box.height - 12)
  await page.mouse.up()
  await expect(page.getByText('2 moves')).toBeVisible()
  await expect(todo).toBeVisible()
})

for (const width of [375, 700, 1024, 1440]) {
  test(`a page has one bar at ${width}: its name is the heading, its buttons stay in the bar`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await page.goto('/apps/harbour')
    const bar = page.getByRole('banner').first()
    const name = page.getByRole('main').getByRole('heading', { level: 1 })
    await expect(name).toBeVisible()
    await expect(bar.getByRole('button', { name: 'Start sprint' })).toBeInViewport()
    expect(await name.evaluate((title) => title.scrollWidth - title.clientWidth)).toBeLessThanOrEqual(1)
    expect((await bar.boundingBox())?.height).toBeLessThanOrEqual(56)
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0)
  })
}

test('a title that has scrolled away stands in the bar, and a dialog from a menu there gives the keyboard back', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 320 })
  await page.goto('/apps/harbour')
  const bar = page.getByRole('banner').first()
  const named = bar.locator('[data-slot="header-title"]')
  const name = page.getByRole('main').getByRole('heading', { level: 1 })
  await expect(name).toBeVisible()
  await expect(named).toHaveCount(0)
  await name.hover()
  await page.mouse.wheel(0, 400)
  await expect(named).toHaveText((await name.textContent()) ?? '')
  const menu = bar.getByRole('button', { name: 'Project', exact: true })
  await menu.focus()
  await page.keyboard.press('Enter')
  await page.getByRole('menuitem', { name: 'Move project' }).press('Enter')
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(menu).toBeFocused()
})
