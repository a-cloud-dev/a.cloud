import { expect, test, type Page } from '@playwright/test'
import { ADMIN } from './helpers'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')
test.use({ locale: 'en-US' })

type Book = { id: string; name: string; isDefault: boolean }

async function xsrf(page: Page): Promise<string> {
  const cookie = (await page.context().cookies()).find((entry) => entry.name === 'XSRF-TOKEN')
  if (!cookie) throw new Error('no XSRF cookie')
  return decodeURIComponent(cookie.value)
}

async function api(page: Page) {
  if (!(await page.context().cookies()).some((entry) => entry.name === 'XSRF-TOKEN')) await page.goto('/contacts')
  const headers = { Accept: 'application/json', 'X-XSRF-TOKEN': await xsrf(page) }
  return { page, headers }
}

async function book(page: Page): Promise<string> {
  const { headers } = await api(page)
  const books: Book[] = await (await page.request.get('/contacts/books', { headers })).json()
  const found = books.find((entry) => entry.isDefault) ?? books[0]
  if (!found) throw new Error('no address book')
  return found.id
}

const card = (uid: string, name: string, extra = '') => `BEGIN:VCARD\r\nVERSION:3.0\r\nUID:${uid}\r\nFN:${name}\r\nN:${name.split(' ').slice(1).join(' ')};${name.split(' ')[0]};;;\r\n${extra}END:VCARD\r\n`

async function importCards(page: Page, text: string, into?: string): Promise<{ created: number; skipped: number; failed: string[] }> {
  const id = into ?? (await book(page))
  const response = await page.request.post(`/contacts/books/${id}/import`, { data: text, headers: { 'X-XSRF-TOKEN': await xsrf(page), 'Content-Type': 'text/vcard', Accept: 'application/json' } })
  expect(response.status(), await response.text()).toBeLessThan(300)
  return response.json()
}


const unique = (label: string) => `${label}${Date.now().toString(36)}${Math.floor(Math.random() * 1000)}`

test('opens the contacts app with its mark, search and sidebar', async ({ page }) => {
  await page.goto('/contacts')
  await expect(page.getByRole('link', { name: 'Contacts' }).first()).toBeVisible()
  await expect(page.getByRole('search')).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'Contacts navigation' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'New', exact: true }).first()).toBeVisible()
  expect(ADMIN.login).toBe('admin')
})

test('creates a contact on the edit page, finds it by search and keeps it after reload', async ({ page }) => {
  const name = unique('Zelda Create')
  const [first, last] = name.split(' ')
  await page.goto('/contacts')
  await page.getByRole('button', { name: 'New', exact: true }).first().click()
  await page.getByRole('menuitem', { name: 'Contact', exact: true }).click()
  await expect(page).toHaveURL(/mode=new/)
  await page.getByLabel('First name').fill(first ?? '')
  await page.getByLabel('Last name').fill(last ?? '')
  await page.getByRole('button', { name: 'Add email' }).click()
  await page.getByLabel('Email', { exact: true }).fill('zelda@example.org')
  await page.getByRole('button', { name: 'Add phone' }).click()
  await page.getByLabel('Phone', { exact: true }).fill('+49 170 1234567')
  await page.getByLabel('Company').fill('Hyrule GmbH')
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(name)
  await expect(page.getByRole('link', { name: 'zelda@example.org' })).toHaveAttribute('href', 'mailto:zelda@example.org')
  await page.getByRole('button', { name: 'Back to contacts' }).click()
  await page.getByRole('searchbox', { name: 'Search contacts' }).fill(name)
  await expect(page.getByRole('listitem').filter({ hasText: name })).toHaveCount(1)
  await page.reload()
  await page.getByRole('searchbox', { name: 'Search contacts' }).fill(name)
  await expect(page.getByRole('listitem').filter({ hasText: 'Hyrule GmbH' })).toHaveCount(1)
})

const basic = `Basic ${Buffer.from(`${ADMIN.login}:${ADMIN.password}`).toString('base64')}`

async function dav(page: Page, uid: string, method: 'PUT' | 'GET', body?: string) {
  const id = await book(page)
  const url = `/remote.php/dav/addressbooks/users/${ADMIN.login}/${id}/${uid}.vcf`
  return page.request.fetch(url, { method, data: body, headers: { Authorization: basic, 'Content-Type': 'text/vcard; charset=utf-8' } })
}

async function openContact(page: Page, name: string): Promise<void> {
  await page.goto('/contacts')
  await page.getByRole('searchbox', { name: 'Search contacts' }).fill(name)
  await expect(page.getByRole('heading', { level: 1, name: '1 result' })).toBeVisible()
  await page.getByRole('listitem').filter({ hasText: name }).getByRole('link', { name }).click()
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(name)
}

test('opening a contact right after typing in search is not undone by the pending search', async ({ page }) => {
  const name = `Aaa Racer ${Date.now().toString(36)}`
  const uid = `race-${Date.now().toString(36)}`
  expect((await dav(page, uid, 'PUT', card(uid, name, ''))).ok()).toBe(true)
  await page.goto('/contacts')
  await expect(page.getByRole('link', { name })).toBeVisible()
  await page.getByRole('searchbox', { name: 'Search contacts' }).pressSequentially('zz')
  await page.getByRole('link', { name }).click()
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(name)
  await page.waitForTimeout(600)
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(name)
  expect(new URL(page.url()).searchParams.get('q')).toBeNull()
})

test('a card written by a phone with unknown properties is edited in the web and keeps them', async ({ page }) => {
  const name = unique('Phone Davperson')
  const uid = `dav-${Date.now().toString(36)}`
  const extra = 'TEL;TYPE=CELL:+49 1\r\nX-ZZ-CUSTOM:keepme\r\nX-SOCIALPROFILE;TYPE=mastodon:https://social.example/@zed\r\nTITLE:Pilot\r\n'
  const put = await dav(page, uid, 'PUT', card(uid, name, extra))
  expect(put.status(), await put.text()).toBeLessThan(300)
  await openContact(page, name)
  await page.getByRole('button', { name: 'Edit in form' }).click()
  await expect(page.getByRole('heading', { name: 'Edit contact' })).toBeVisible()
  await page.getByLabel('Phone', { exact: true }).fill('+49 2 222')
  await page.getByLabel('Company').fill('Sky Inc')
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(page.getByLabel('Phone', { exact: true })).toHaveValue('+49 2 222')
  const stored = await (await dav(page, uid, 'GET')).text()
  expect(stored).toContain('X-ZZ-CUSTOM:keepme')
  expect(stored).toContain('X-SOCIALPROFILE')
  expect(stored).toContain('social.example/@zed')
  expect(stored).toContain('TITLE:Pilot')
  expect(stored).toContain('+49 2 222')
  expect(stored).toContain('Sky Inc')
})

test('undo through the snackbar and with the keyboard restores edits and deletions', async ({ page }) => {
  const name = unique('Undo Person')
  await importCards(page, card(`u-${Date.now()}`, name, 'TEL;TYPE=HOME:111\r\n'))
  await openContact(page, name)
  await page.getByRole('button', { name: 'Edit in form' }).click()
  await expect(page.getByRole('heading', { name: 'Edit contact' })).toBeVisible()
  await page.getByLabel('Phone', { exact: true }).fill('222')
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(page.getByLabel('Phone', { exact: true })).toHaveValue('222')
  await page.getByRole('region', { name: /Notifications/ }).getByRole('button', { name: 'Undo' }).first().click()
  await expect(page.getByLabel('Phone', { exact: true })).toHaveValue('111')
  await page.getByRole('button', { name: `More actions for ${name}` }).click()
  await page.getByRole('menuitem', { name: 'Delete' }).click()
  await expect(page.getByRole('button', { name: 'Back to contacts' })).toHaveCount(0)
  await expect(page.getByRole('listitem').filter({ hasText: name })).toHaveCount(0)
  await page.keyboard.press('Control+z')
  await expect(page.getByRole('listitem').filter({ hasText: name })).toHaveCount(1)
})

test('a conflict keeps the input and saves only my changes on top of the newer card', async ({ page }) => {
  const name = unique('Conflict Person')
  const uid = `c-${Date.now().toString(36)}`
  await importCards(page, card(uid, name, 'TEL;TYPE=HOME:111\r\nEMAIL;TYPE=WORK:old@example.org\r\n'))
  await openContact(page, name)
  await page.getByRole('button', { name: 'Edit in form' }).click()
  await expect(page.getByRole('heading', { name: 'Edit contact' })).toBeVisible()
  await page.getByLabel('Phone', { exact: true }).fill('999')
  const changed = await dav(page, uid, 'PUT', card(uid, name, 'TEL;TYPE=HOME:111\r\nEMAIL;TYPE=WORK:newer@example.org\r\n'))
  expect(changed.status()).toBeLessThan(300)
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(page.getByRole('alert').filter({ hasText: 'changed elsewhere' })).toBeVisible()
  await expect(page.getByLabel('Phone', { exact: true })).toHaveValue('999')
  await page.getByRole('button', { name: 'Save anyway' }).click()
  await expect(page.getByLabel('Phone', { exact: true })).toHaveValue('999')
  const stored = await (await dav(page, uid, 'GET')).text()
  expect(stored).toContain('999')
  expect(stored).toContain('newer@example.org')
})

const search = (page: Page) => page.getByRole('searchbox', { name: 'Search contacts' })
const rowOf = (page: Page, name: string) => page.getByRole('listitem').filter({ hasText: name })

test('selecting several contacts applies, renames and deletes a label with undo', async ({ page }) => {
  const tag = unique('Lab')
  const names = [`${tag}a Person`, `${tag}b Person`]
  await importCards(page, names.map((name, at) => card(`l-${tag}-${at}`, name)).join(''))
  await page.goto('/contacts')
  await search(page).fill(tag)
  await expect(page.getByRole('heading', { level: 1, name: '2 results' })).toBeVisible()
  for (const name of names) await page.getByRole('checkbox', { name: `Select ${name}` }).check()
  await expect(page.getByRole('toolbar', { name: 'Selected contacts' })).toContainText('2 selected')
  await page.getByRole('button', { name: 'Manage labels' }).click()
  await page.getByRole('menuitem', { name: 'Create label' }).click()
  await page.getByLabel('Label name').fill(`Club ${tag}`)
  await page.getByRole('button', { name: 'Create and apply' }).click()
  const nav = page.getByRole('navigation', { name: 'Contacts navigation' })
  await expect(nav.getByRole('link', { name: `Club ${tag} 2` })).toBeVisible()
  await nav.getByRole('link', { name: `Club ${tag} 2` }).click()
  await expect(page.getByRole('heading', { level: 1, name: `Club ${tag} (2)` })).toBeVisible()
  await nav.getByRole('button', { name: `More actions for Club ${tag}` }).click()
  await page.getByRole('menuitem', { name: 'Rename label' }).click()
  await page.getByLabel('Label name').fill(`Team ${tag}`)
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(nav.getByRole('link', { name: `Team ${tag} 2` })).toBeVisible()
  await nav.getByRole('button', { name: `More actions for Team ${tag}` }).click()
  await page.getByRole('menuitem', { name: 'Delete label' }).click()
  await page.getByRole('button', { name: 'Delete', exact: true }).click()
  await expect(nav.getByRole('link', { name: new RegExp(`Team ${tag}`) })).toHaveCount(0)
  await page.getByRole('region', { name: /Notifications/ }).getByRole('listitem').filter({ hasText: 'deleted' }).getByRole('button', { name: 'Undo' }).click()
  await expect(nav.getByRole('link', { name: `Team ${tag} 2` })).toBeVisible()
})

test('merge suggestions show the cards side by side, merge as one undoable step', async ({ page }) => {
  const tag = unique('Dup')
  const mail = `${tag.toLowerCase()}@example.org`
  await importCards(page, card(`d1-${tag}`, `${tag}x Person`, `EMAIL:${mail}\r\n`) + card(`d2-${tag}`, `${tag}y Person`, `EMAIL:${mail}\r\nTEL:555\r\n`))
  await page.goto('/contacts?mode=merge')
  const group = page.getByRole('region', { name: 'Merge suggestion' }).filter({ hasText: mail })
  await expect(group.getByText('Merged contact')).toBeVisible()
  await group.getByRole('button', { name: 'Merge', exact: true }).click()
  await expect(page.getByText('Contacts merged')).toBeVisible()
  await expect(group).toHaveCount(0)
  await page.getByRole('region', { name: /Notifications/ }).getByRole('button', { name: 'Undo' }).first().click()
  await expect(group).toHaveCount(1)
  await page.goto('/contacts')
  await search(page).fill(tag)
  await expect(rowOf(page, tag)).toHaveCount(2)
})

test('imports a vCard file with a clear result and exports a selection', async ({ page }) => {
  const tag = unique('Imp')
  await page.goto('/contacts?mode=import')
  const file = card(`i1-${tag}`, `${tag}a Person`) + card(`i2-${tag}`, `${tag}b Person`) + 'BEGIN:VCARD\r\nVERSION:3.0\r\nBROKEN\r\nEND:VCARD\r\n'
  await page.locator('input[type=file]').setInputFiles({ name: 'people.vcf', mimeType: 'text/vcard', buffer: Buffer.from(file) })
  await expect(page.getByText('“people.vcf” was imported.')).toBeVisible()
  await expect(page.getByText(/2 contacts created/)).toBeVisible()
  await page.goto('/contacts')
  await search(page).fill(tag)
  await expect(page.getByRole('heading', { level: 1, name: '2 results' })).toBeVisible()
  await page.getByRole('checkbox', { name: `Select ${tag}a Person` }).check()
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Export selected' }).click()
  const saved = await download
  expect(saved.suggestedFilename()).toBe('contacts.vcf')
})

test('thousands of contacts stay fast: the list is one page of 100 rows with a pager that reaches the end', async ({ page }) => {
  const total = 4_000
  for (let from = 0; from < total; from += 2000) {
    const cards = Array.from({ length: 2000 }, (_, at) => from + at).map((n) => card(`bulk-${n}`, `Bulk${String(n).padStart(5, '0')} Zed`)).join('')
    const result = await importCards(page, cards)
    expect(result.created + result.skipped).toBe(2000)
  }
  const started = Date.now()
  await page.goto('/contacts')
  await expect(rowOf(page, 'Bulk00000')).toBeVisible()
  test.info().annotations.push({ type: 'first-paint-ms', description: String(Date.now() - started) })
  expect(await page.getByRole('listitem').count()).toBe(100)
  await expect(page.getByText(/^1–100 of \d/)).toBeVisible()
  await page.getByRole('button', { name: 'Next page' }).click()
  await expect(page).toHaveURL(/offset=100/)
  await expect(rowOf(page, 'Bulk00100')).toBeVisible()
  expect(await page.getByRole('listitem').count()).toBe(100)
  await page.getByRole('button', { name: 'Previous page' }).click()
  await expect(rowOf(page, 'Bulk00000')).toBeVisible()
  await search(page).fill('Bulk03999')
  await expect(rowOf(page, 'Bulk03999')).toHaveCount(1)
  await expect(page.getByRole('listitem')).toHaveCount(1)
})
