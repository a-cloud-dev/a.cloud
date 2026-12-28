import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { makeFolder, putFile, rootFolderId, signIn, unique } from './helpers'

test.setTimeout(120_000)
test.describe.configure({ mode: 'serial' })

const COUNT = 1200

let seeded: string | null = null

const row = (page: Page, name: string) => page.getByRole('row').filter({ hasText: name })

async function seedBigFolder(page: Page): Promise<string> {
  if (seeded !== null) {
    await page.goto('/files')
    await row(page, seeded).dblclick()
    await expect(page.getByRole('navigation', { name: 'Folder path' }).locator('[aria-current="page"]').filter({ hasText: seeded })).toBeVisible()
    return seeded
  }
  const name = unique('Big')
  seeded = name
  const parent = await rootFolderId(page)
  const folder = await makeFolder(page, parent, name)
  const names = Array.from({ length: COUNT - 4 }, (_, index) => `f${String(index).padStart(5, '0')}.txt`)
  for (let start = 0; start < names.length; start += 16) {
    await Promise.all(names.slice(start, start + 16).map((file) => putFile(page, folder, file, 'x')))
  }
  for (let index = 0; index < 4; index += 1) await putFile(page, folder, `zz-report-${index}.pdf`, '%PDF-1.4', 'application/pdf')
  await page.goto('/files')
  await row(page, name).dblclick()
  await expect(page.getByRole('navigation', { name: 'Folder path' }).locator('[aria-current="page"]').filter({ hasText: name })).toBeVisible()
  return name
}

async function scrollTo(page: Page, name: string): Promise<void> {
  await page.mouse.move(700, 500)
  const way = () =>
    page.evaluate((wanted) => {
      const rows = [...document.querySelectorAll('[role=row]')].map((one) => one.textContent)
      if (rows.some((one) => one.includes(wanted))) return 0
      const drawn = rows.flatMap((one) => /f\d{5}\.txt/.exec(one)?.[0] ?? [])
      return (drawn.at(-1) ?? '') > wanted ? -1 : 1
    }, name)
  await expect(async () => {
    const step = await way()
    await page.mouse.wheel(0, step * 500)
    expect(step).toBe(0)
    await row(page, name).scrollIntoViewIfNeeded({ timeout: 1_000 })
    await expect(row(page, name)).toBeInViewport({ timeout: 1_000 })
  }).toPass({ timeout: 90_000, intervals: [30] })
}

test.beforeAll(async ({ browser, cloud }) => {
  test.setTimeout(900_000)
  const context = await browser.newContext({ baseURL: cloud.url, storageState: cloud.admin, locale: 'en-US' })
  const page = await context.newPage()
  await seedBigFolder(page)
  await context.close()
})

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

test('a filter asks the server and finds files that are not on the first page', async ({ page }) => {
  await seedBigFolder(page)
  await expect(row(page, 'zz-report-0.pdf')).toHaveCount(0)
  await page.getByRole('button', { name: 'Type' }).click()
  await page.getByRole('menuitemcheckbox', { name: 'PDFs' }).click()
  await expect(row(page, 'zz-report-0.pdf')).toBeVisible()
  await expect(row(page, 'f00000.txt')).toHaveCount(0)
  await page.getByRole('button', { name: /Reset|Clear/ }).click()
  await expect(row(page, 'f00000.txt')).toBeVisible()
})

test('a long folder opens with its first page and loads the rest down to its last file', async ({ page }) => {
  await seedBigFolder(page)
  await expect(row(page, 'f00000.txt')).toBeVisible()
  expect(await page.getByRole('row').count()).toBeLessThan(COUNT / 2)
  await scrollTo(page, 'zz-report-3.pdf')
  await expect(page.getByRole('grid')).toHaveAttribute('aria-rowcount', String(COUNT + 1))
})

test('who scrolls on while the next rows arrive is not taken back', async ({ page }) => {
  await seedBigFolder(page)
  await expect(row(page, 'f00000.txt')).toBeVisible()
  const place = await page.evaluate(async () => {
    const box = document.querySelector('[role=grid]')?.closest('[scroll-region]')
    if (!box) return null
    const before = box.scrollHeight
    const frame = () => new Promise((done) => requestAnimationFrame(done))
    const scrolledOn = new Promise<number>((done) => {
      const watch = new MutationObserver(() => {
        if (box.scrollHeight === before) return
        watch.disconnect()
        box.scrollTop += 1000
        done(box.scrollTop)
      })
      watch.observe(box, { subtree: true, childList: true, attributes: true })
    })
    box.scrollTop = before
    const wanted = await scrolledOn
    for (let count = 0; count < 5; count += 1) await frame()
    return { wanted, stands: box.scrollTop }
  })
  expect(place?.wanted).toBeGreaterThan(1000)
  expect(place?.stands).toBe(place?.wanted)
})

test('rename, star and delete on a later page show at once and stay right', async ({ page }) => {
  await seedBigFolder(page)
  await scrollTo(page, 'zz-report-3.pdf')
  await row(page, 'zz-report-3.pdf').click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Rename' }).click()
  await page.getByRole('textbox', { name: 'Name' }).fill('renamed-late.pdf')
  await page.keyboard.press('Enter')
  await expect(row(page, 'renamed-late.pdf')).toBeVisible()
  await expect(row(page, 'zz-report-3.pdf')).toHaveCount(0)

  await row(page, 'zz-report-2.pdf').click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Move to trash' }).click()
  await expect(row(page, 'zz-report-2.pdf')).toHaveCount(0)

  await row(page, 'zz-report-1.pdf').click({ button: 'right' })
  await page.getByRole('menuitem', { name: /Add to starred|Star/ }).click()
  await expect(row(page, 'zz-report-1.pdf')).toBeVisible()

  await page.reload()
  await scrollTo(page, 'zz-report-1.pdf')
  await expect(row(page, 'renamed-late.pdf')).toBeVisible()
  await expect(row(page, 'zz-report-3.pdf')).toHaveCount(0)
  await expect(row(page, 'zz-report-2.pdf')).toHaveCount(0)
})

test('only the rows in view are drawn, and keyboard, select all and going back reach the others', async ({ page }) => {
  await seedBigFolder(page)
  await scrollTo(page, 'f00600.txt')
  expect(await page.getByRole('row').count()).toBeLessThan(80)

  await page.getByRole('grid').focus()
  await page.keyboard.press('Home')
  await expect(row(page, 'f00000.txt')).toHaveAttribute('aria-selected', 'true')
  await expect(row(page, 'f00000.txt')).toBeInViewport()
  await page.keyboard.press('ControlOrMeta+a')
  const selection = page.getByRole('toolbar', { name: 'Actions for the selection' }).getByRole('status')
  await expect(selection).toHaveText(/1,(199|200) selected/, { timeout: 60_000 })
  const rows = Number((await selection.textContent())?.replace(/\D/g, '')) + 1
  await expect(page.getByRole('grid')).toHaveAttribute('aria-rowcount', String(rows))
  await page.keyboard.press('Escape')
  await page.keyboard.press('End')
  await expect(page.locator('[role=row][aria-selected=true]')).toBeInViewport()
  await expect(page.locator('[role=row][aria-selected=true]')).toHaveAttribute('aria-rowindex', String(rows))

  await page.keyboard.press('Home')
  await scrollTo(page, 'f00300.txt')
  await expect(row(page, 'f00300.txt')).toBeInViewport()
  await page.getByRole('link', { name: 'Starred' }).click()
  await expect(page).toHaveURL(/starred/)
  await page.goBack()
  await expect(row(page, 'f00300.txt')).toBeInViewport()
})

test('tiles draw the lines in view and the keyboard reaches the last tile', async ({ page }) => {
  await seedBigFolder(page)
  await page.getByRole('radio', { name: 'Grid layout' }).click()
  await expect(page.getByRole('gridcell', { name: /f00000\.txt/ })).toBeVisible()
  await page.getByRole('grid').focus()
  await page.keyboard.press('ControlOrMeta+a')
  const selection = page.getByRole('toolbar', { name: 'Actions for the selection' }).getByRole('status')
  await expect(selection).toHaveText(/1,(199|200) selected/, { timeout: 60_000 })
  await page.keyboard.press('Escape')
  await page.keyboard.press('End')
  await expect(page.locator('[role=gridcell][aria-selected=true]')).toBeInViewport()
  await expect(page.locator('[role=gridcell][aria-selected=true]')).toContainText('zz-report')
  expect(await page.getByRole('gridcell').count()).toBeLessThan(120)
  await page.getByRole('radio', { name: 'List layout' }).click()
})
