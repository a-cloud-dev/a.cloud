import { expect, test, type Browser, type Page } from '@playwright/test'
import { signIn, unique } from './helpers'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')
test.use({ locale: 'en-US', timezoneId: 'Europe/Berlin', storageState: 'resources/e2e/.auth/admin.json' })

const HOUR_HEIGHT = 48

type Wire = { id: string; uid: string; calendarId: string; title: string; start: string; location: string; sequence: number; recurrenceRules: unknown[]; recurrenceOverrides: Record<string, unknown> }

async function token(page: Page): Promise<string> {
  const cookie = (await page.context().cookies()).find((entry) => entry.name === 'XSRF-TOKEN')
  if (!cookie) throw new Error('no XSRF cookie')
  return decodeURIComponent(cookie.value)
}

async function headers(page: Page): Promise<Record<string, string>> {
  return { Accept: 'application/json', 'X-XSRF-TOKEN': await token(page) }
}

async function calendarId(page: Page): Promise<string> {
  const listed: Array<{ id: string }> = await (await page.request.get('/calendar/calendars', { headers: await headers(page) })).json()
  const first = listed[0]
  if (first) return first.id
  const created = await page.request.post('/calendar/calendars', { data: { name: 'Personal', color: '#039be5', timeZone: null }, headers: await headers(page) })
  expect(created.ok()).toBe(true)
  const made: { id: string } = await created.json()
  return made.id
}

function mondayOfThisWeek(): string {
  const now = new Date()
  const monday = new Date(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7)))
  return monday.toISOString().slice(0, 10)
}

async function createEvent(page: Page, title: string, day: string, repeat: boolean): Promise<void> {
  titles.push(title)
  const fields = {
    title, description: '', location: '', start: `${day}T10:00:00`, timeZone: 'Europe/Berlin', duration: 'PT1H', showWithoutTime: false, status: 'confirmed', freeBusyStatus: 'busy', privacy: 'public', color: null,
    participants: {}, links: {}, alerts: [], kind: 'event', bufferBefore: 0, bufferAfter: 0,
  }
  const response = await page.request.post('/calendar/events', { data: { calendarId: await calendarId(page), fields, recurrenceRules: repeat ? [{ frequency: 'daily', count: 10 }] : [] }, headers: await headers(page) })
  expect(response.status(), await response.text()).toBeLessThan(300)
}

async function stored(page: Page, title: string): Promise<Wire[]> {
  const from = Date.now() - 60 * 86_400_000
  const to = Date.now() + 60 * 86_400_000
  const range: { events: Wire[] } = await (await page.request.get(`/calendar/events?from=${from}&to=${to}`, { headers: await headers(page) })).json()
  return range.events.filter((event) => event.title === title)
}

async function openCalendar(page: Page): Promise<void> {
  await page.goto('/calendar')
  await expect(page.locator('[role=gridcell][data-day]').first()).toBeVisible()
}

async function farWeek(page: Page): Promise<void> {
  for (let step = 0; step < 4; step += 1) await page.getByRole('button', { name: 'Next period' }).first().click()
  await expect(page.locator('[role=gridcell][data-day]').first()).toBeVisible()
}

async function dragEvent(page: Page, title: string, dayOffset: number, hours: number, index = 0): Promise<void> {
  const block = page.locator('[data-occ]', { hasText: title }).nth(index)
  const box = await block.boundingBox()
  if (!box) throw new Error('event not visible')
  const x = box.x + box.width / 2
  const y = box.y + 14
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + dayOffset * box.width, y + hours * HOUR_HEIGHT, { steps: 10 })
  await page.mouse.up()
}

const titles: string[] = []

test.beforeEach(async ({ page }) => {
  titles.length = 0
  await signIn(page)
})

test.afterEach(async ({ page }) => {
  for (const title of titles) {
    for (const event of await stored(page, title)) {
      await page.request.delete(`/calendar/calendars/${encodeURIComponent(event.calendarId)}/events/${encodeURIComponent(event.uid)}?scope=all`, { headers: await headers(page) })
    }
  }
})

test('create by dragging, then reload keeps it and a second browser sees it', async ({ page, browser }) => {
  const title = unique('Planung')
  titles.push(title)
  await openCalendar(page)
  await farWeek(page)
  const cell = page.locator('[role=gridcell][data-day]').nth(3)
  const box = await cell.boundingBox()
  if (!box) throw new Error('no day column')
  const x = box.x + box.width / 2
  await page.mouse.move(x, box.y + 14.5 * HOUR_HEIGHT)
  await page.mouse.down()
  await page.mouse.move(x, box.y + 16 * HOUR_HEIGHT, { steps: 8 })
  await page.mouse.up()
  const quick = page.getByPlaceholder('Add title and time')
  await expect(quick).toBeFocused()
  await quick.fill(title)
  await quick.press('Enter')
  await expect(page.locator('[data-occ]', { hasText: title })).toBeVisible()
  await expect.poll(async () => (await stored(page, title)).length).toBe(1)
  await page.reload()
  await farWeek(page)
  await expect(page.locator('[data-occ]', { hasText: title })).toBeVisible()
  await seenBySecondBrowser(browser, new URL(page.url()).origin, title)
})

async function seenBySecondBrowser(browser: Browser, baseURL: string, title: string): Promise<void> {
  const context = await browser.newContext({ baseURL, locale: 'en-US', timezoneId: 'Europe/Berlin', storageState: 'resources/e2e/.auth/admin.json' })
  const other = await context.newPage()
  await other.goto('/files')
  await expect(other).toHaveURL(/\/files/)
  await openCalendar(other)
  await farWeek(other)
  await expect(other.locator('[data-occ]', { hasText: title })).toBeVisible()
  await context.close()
}

test('moving a single event, undo and redo', async ({ page }) => {
  const title = unique('Einzeln')
  await createEvent(page, title, mondayOfThisWeek(), false)
  await openCalendar(page)
  const before = (await stored(page, title))[0]
  if (!before) throw new Error('missing')
  await dragEvent(page, title, 1, 2)
  await expect.poll(async () => (await stored(page, title))[0]?.start).not.toBe(before.start)
  const moved = (await stored(page, title))[0]?.start
  await expect(page.getByRole('button', { name: /Undo \(Ctrl/ })).toBeEnabled()
  await page.keyboard.press('Control+z')
  await expect.poll(async () => (await stored(page, title))[0]?.start).toBe(before.start)
  await page.keyboard.press('Control+Shift+z')
  await expect.poll(async () => (await stored(page, title))[0]?.start).toBe(moved)
})

test('the keyboard moves an event to the next day, keeps the focus on it and opens it from the month', async ({ page }) => {
  const title = unique('Tastatur')
  const monday = mondayOfThisWeek()
  await createEvent(page, title, monday, false)
  await openCalendar(page)
  const block = page.locator('[data-occ]', { hasText: title })
  await block.focus()
  await page.keyboard.press('Shift+ArrowRight')
  await expect.poll(async () => (await stored(page, title))[0]?.start).toBe(`${new Date(Date.parse(monday) + 86_400_000).toISOString().slice(0, 10)}T10:00:00`)
  await expect(block).toBeFocused()
  await page.keyboard.press('Shift+ArrowDown')
  await expect.poll(async () => (await stored(page, title))[0]?.start).toMatch(/T10:15:00$/)
  await page.getByRole('radio', { name: 'Month' }).click()
  await page.locator('[data-occ]', { hasText: title }).focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog', { name: title })).toBeVisible()
})

test('Escape during a drag leaves the event where it was', async ({ page }) => {
  const title = unique('Abbruch')
  await createEvent(page, title, mondayOfThisWeek(), false)
  await openCalendar(page)
  const block = page.locator('[data-occ]', { hasText: title })
  const before = await block.boundingBox()
  if (!before) throw new Error('event not visible')
  await page.mouse.move(before.x + before.width / 2, before.y + 14)
  await page.mouse.down()
  await page.mouse.move(before.x + before.width * 1.5, before.y + 14 + 2 * HOUR_HEIGHT, { steps: 6 })
  await page.keyboard.press('Escape')
  await page.mouse.up()
  expect(await block.boundingBox()).toEqual(before)
  expect((await stored(page, title))[0]?.sequence).toBe(0)
})

test('editing a series: this event, this and following, all events', async ({ page }) => {
  const title = unique('Serie')
  await createEvent(page, title, mondayOfThisWeek(), true)
  await openCalendar(page)
  await dragEvent(page, title, 0, 2)
  await page.getByRole('radio', { name: 'This event' }).check()
  await page.getByRole('button', { name: 'OK', exact: true }).click()
  await expect.poll(async () => Object.keys((await stored(page, title))[0]?.recurrenceOverrides ?? {}).length).toBe(1)

  await dragEvent(page, title, 0, 1, 2)
  await page.getByRole('radio', { name: 'This and following events' }).check()
  await page.getByRole('button', { name: 'OK', exact: true }).click()
  await expect.poll(async () => (await stored(page, title)).length).toBe(2)

  await expect(page.getByRole('button', { name: /Undo \(Ctrl/ })).toBeEnabled()
  await page.keyboard.press('Control+z')
  await expect.poll(async () => (await stored(page, title)).length).toBe(1)

  await dragEvent(page, title, 0, 1)
  await page.getByRole('radio', { name: 'All events' }).check()
  await page.getByRole('button', { name: 'OK', exact: true }).click()
  await expect.poll(async () => (await stored(page, title))[0]?.start).not.toBe(`${mondayOfThisWeek()}T10:00:00`)
})

test('an undo is refused when somebody else changed the event meanwhile', async ({ page, browser }) => {
  const title = unique('Streit')
  await createEvent(page, title, mondayOfThisWeek(), false)
  await openCalendar(page)
  await dragEvent(page, title, 1, 1)
  await expect.poll(async () => (await stored(page, title))[0]?.sequence).toBeGreaterThan(0)
  const context = await browser.newContext({ baseURL: new URL(page.url()).origin, locale: 'en-US', timezoneId: 'Europe/Berlin', storageState: 'resources/e2e/.auth/admin.json' })
  const other = await context.newPage()
  await other.goto('/files')
  await expect(other).toHaveURL(/\/files/)
  const current = (await stored(other, title))[0]
  if (!current) throw new Error('missing')
  const changed = await other.request.put(`/calendar/calendars/${encodeURIComponent(current.calendarId)}/events/${encodeURIComponent(current.uid)}`, {
    data: { scope: 'all', patch: { title: `${title} extern` }, expectedSequence: current.sequence },
    headers: await headers(other),
  })
  expect(changed.ok()).toBe(true)
  await context.close()
  await expect(page.getByRole('button', { name: /Undo \(Ctrl/ })).toBeEnabled()
  await page.keyboard.press('Control+z')
  await expect(page.getByText('Somebody changed this event meanwhile')).toBeVisible()
})

test('quick creation preserves details in the full page editor and after reload', async ({ page }) => {
  const title = unique('Planning')
  titles.push(title)
  await openCalendar(page)
  const cell = page.locator('[role=gridcell][data-day]').first()
  const box = await cell.boundingBox()
  if (!box) throw new Error('no day column')
  await page.mouse.click(box.x + box.width / 2, box.y + 14 * HOUR_HEIGHT)
  const quick = page.getByPlaceholder('Add title and time')
  await quick.fill(`${title} tomorrow 1pm at Cafe Nord`)
  await expect(page.getByText('Cafe Nord', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'More options' }).click()
  const editor = page.getByRole('dialog', { name: 'Details' })
  await expect(editor).toBeVisible()
  await expect(editor.getByLabel('Add title', { exact: true })).toHaveValue(title)
  await expect(editor.getByLabel('Location')).toHaveValue('Cafe Nord')
  const tomorrow = await page.evaluate(() => {
    const date = new Date()
    date.setDate(date.getDate() + 1)
    return new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', year: 'numeric' }).format(date)
  })
  await expect(editor.getByRole('textbox', { name: 'Start', exact: true })).toHaveValue(tomorrow)
  await expect(editor.getByRole('combobox', { name: 'Start · Time', exact: true })).toHaveValue('13:00')
  await editor.getByRole('button', { name: 'Save', exact: true }).click()
  await expect.poll(async () => (await stored(page, title)).length).toBe(1)
  expect((await stored(page, title))[0]?.location).toBe('Cafe Nord')
  await page.reload()
  await expect(page.locator('[role=gridcell][data-day]').first()).toBeVisible()
  if (new Date().getDay() === 0) await page.getByRole('button', { name: 'Next period' }).first().click()
  await expect(page.locator('[data-occ]', { hasText: title })).toBeVisible()
})
