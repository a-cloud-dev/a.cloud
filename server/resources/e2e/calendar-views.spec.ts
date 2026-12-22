import { writeFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { signIn } from './helpers'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')
test.use({ locale: 'en-US', timezoneId: 'Europe/Berlin' })

async function openCalendar(page: import('@playwright/test').Page): Promise<void> {
  await signIn(page)
  await page.goto('/calendar')
  await expect(page.getByRole('button', { name: 'Today' })).toBeVisible()
}

test('the year view shows twelve months and a day opens the day view', async ({ page }) => {
  await openCalendar(page)
  await page.getByRole('radio', { name: 'Year' }).click()
  await expect(page.getByRole('group', { name: 'Year overview' })).toBeVisible()
  await expect(page.getByRole('group', { name: 'Year overview' }).locator('section')).toHaveCount(12)
  await page.getByRole('group', { name: 'Year overview' }).getByRole('button', { name: /^Open / }).first().waitFor()
  await page.getByRole('group', { name: 'Year overview' }).locator('[aria-current=date]').click()
  await expect(page.getByRole('radio', { name: 'Day', exact: true })).toBeChecked()
})

test('settings hide the weekend columns of the month view and survive a reload', async ({ page }) => {
  await openCalendar(page)
  await page.getByRole('radio', { name: 'Month' }).click()
  await expect(page.getByRole('columnheader')).toHaveCount(7)
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Settings…' }).click()
  await page.getByLabel('Show weekends').click()
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('columnheader')).toHaveCount(5)
  await page.reload()
  await page.getByRole('radio', { name: 'Month' }).click()
  await expect(page.getByRole('columnheader')).toHaveCount(5)
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Settings…' }).click()
  await page.getByLabel('Show weekends').click()
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('columnheader')).toHaveCount(7)
})

test('a subscription to a private address is refused and an ics file can be imported', async ({ page }) => {
  await openCalendar(page)
  await page.getByRole('button', { name: 'Add calendar' }).click()
  await page.getByText('Subscribe to link').click()
  await page.getByLabel('Name').fill('Feed')
  await page.getByLabel('Calendar link').fill('https://127.0.0.1/feed.ics')
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('This address cannot be used')).toBeVisible()
  await page.keyboard.press('Escape')

  const title = `Imported ${Date.now().toString(36)}`
  const start = new Date(Date.now() + 2 * 86_400_000).toISOString().slice(0, 10).replaceAll('-', '')
  writeFileSync('/tmp/e2e-import.ics', `BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:${title.replaceAll(' ', '-')}@test\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:${start}\r\nSUMMARY:${title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n`)
  await page.getByRole('button', { name: /^Options for / }).first().click()
  const chooser = page.waitForEvent('filechooser')
  await page.getByRole('menuitem', { name: 'Import .ics file' }).click()
  await (await chooser).setFiles('/tmp/e2e-import.ics')
  await expect(page.getByText(/Imported 1 new/)).toBeVisible()
  await page.getByRole('radio', { name: 'Schedule' }).click()
  await expect(page.getByText(title)).toBeVisible()
})

async function post(page: import('@playwright/test').Page, url: string, data: unknown): Promise<void> {
  const cookie = (await page.context().cookies()).find((entry) => entry.name === 'XSRF-TOKEN')
  const response = await page.request.post(url, { data, headers: { Accept: 'application/json', 'X-XSRF-TOKEN': decodeURIComponent(cookie?.value ?? '') } })
  expect(response.status(), await response.text()).toBeLessThan(300)
}

test('find a time reaches people beyond the first page by searching for their name', async ({ page }) => {
  await openCalendar(page)
  const tag = Date.now().toString(36)
  for (let index = 0; index < 22; index += 1) {
    await post(page, '/admin/users', { username: `aa${tag}${index}`, displayName: `Aaron ${tag} ${index}`, email: null, password: 'another-long-password', isAdmin: false, quotaBytes: null })
  }
  await post(page, '/admin/users', { username: `zz${tag}`, displayName: `Zora ${tag} Findable`, email: null, password: 'another-long-password', isAdmin: false, quotaBytes: null })
  await page.goto('/calendar')
  await page.getByRole('button', { name: 'Search for people' }).click()
  await expect(page.getByLabel(`Zora ${tag} Findable`)).toHaveCount(0)
  await page.getByPlaceholder('Search people by name').fill(`Zora ${tag}`)
  await page.getByLabel(`Zora ${tag} Findable`).check()
  await expect(page.getByText('Suggested times')).toBeVisible()
})

test('a link from the bell opens the event of that day', async ({ page }) => {
  await openCalendar(page)
  const title = `Link ${Date.now().toString(36)}`
  const day = new Date(Date.now() + 9 * 86_400_000).toISOString().slice(0, 10)
  const calendars: Array<{ id: string }> = await (await page.request.get('/calendar/calendars', { headers: { Accept: 'application/json' } })).json()
  await post(page, '/calendar/events', {
    calendarId: calendars[0]?.id,
    fields: { title, description: '', location: '', start: `${day}T10:00:00`, timeZone: 'Europe/Berlin', duration: 'PT1H', showWithoutTime: false, status: 'confirmed', freeBusyStatus: 'busy', privacy: 'public', color: null, participants: {}, links: {}, alerts: [], kind: 'event', bufferBefore: 0, bufferAfter: 0 },
    recurrenceRules: [],
  })
  const events: { events: Array<{ title: string; uid: string }> } = await (await page.request.get(`/calendar/events?from=${Date.now()}&to=${Date.now() + 20 * 86_400_000}`, { headers: { Accept: 'application/json' } })).json()
  const uid = events.events.find((event) => event.title === title)?.uid ?? ''
  await page.goto(`/calendar?event=${encodeURIComponent(uid)}&day=${day}`)
  await expect(page.getByRole('dialog', { name: title })).toBeVisible()
  await expect(page).toHaveURL(/\/calendar$/)
})

test('a calendar is shared from its dialog, the role is changed and the access is removed again', async ({ page }) => {
  await openCalendar(page)
  const tag = Date.now().toString(36)
  const name = `Greta ${tag}`
  await post(page, '/admin/users', { username: `greta${tag}`, displayName: name, email: null, password: 'another-long-password', isAdmin: false, quotaBytes: null })
  const open = async () => {
    await page.goto('/calendar')
    await page.getByRole('button', { name: /^Options for / }).first().click()
    await page.getByRole('menuitem', { name: 'Share calendar' }).click()
  }
  await open()
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('combobox', { name: 'Add people or groups' }).fill(name)
  await dialog.getByRole('option', { name }).getByRole('button').click()
  await dialog.getByRole('listitem').filter({ hasText: name }).getByRole('button', { name: 'Permission' }).click()
  await page.getByRole('menuitem', { name: /^Manage/ }).click()
  await expect(dialog.getByRole('listitem').filter({ hasText: name })).toContainText('Manage')
  await open()
  await expect(dialog.getByRole('listitem').filter({ hasText: name })).toContainText('Manage')
  await dialog.getByRole('listitem').filter({ hasText: name }).getByRole('button', { name: 'Permission' }).click()
  await page.getByRole('menuitem', { name: 'Remove access' }).click()
  await expect(dialog.getByText(name)).toHaveCount(0)
  await open()
  await expect(dialog.getByRole('combobox', { name: 'Add people or groups' })).toBeVisible()
  await expect(dialog.getByText(name)).toHaveCount(0)
})
