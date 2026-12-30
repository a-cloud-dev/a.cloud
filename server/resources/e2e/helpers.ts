import { expect, type APIRequestContext, type Locator, type Page } from '@playwright/test'

export const ADMIN = { login: 'admin', password: 'correct-horse-battery-staple', name: 'Ada Admin' }

export const unique = (label: string): string => `${label} ${Date.now().toString(36)}`

export async function completeSetup(page: Page): Promise<void> {
  await page.goto('/setup')
  await page.getByLabel('Full name').fill(ADMIN.name)
  await page.getByLabel('Username').fill(ADMIN.login)
  await page.getByLabel('Password', { exact: true }).fill(ADMIN.password)
  await page.getByLabel('Confirm password').fill(ADMIN.password)
  await page.getByRole('button', { name: 'Create account' }).click()
  await expect(page).toHaveURL(/\/files/)
}

async function confirmsWhenAsked(page: Page, password: string): Promise<void> {
  const dialog = page.getByRole('dialog', { name: 'Confirm it is you' })
  await page.addLocatorHandler(dialog, async () => {
    await dialog.getByLabel('Current password').fill(password)
    await dialog.getByRole('button', { name: 'Confirm', exact: true }).click()
  })
}

export async function signIn(page: Page, login = ADMIN.login, password = ADMIN.password): Promise<void> {
  await confirmsWhenAsked(page, password)
  await page.goto('/files')
  if (page.url().includes('/login')) {
    await page.getByLabel('Username or email').fill(login)
    await page.getByLabel('Password', { exact: true }).fill(password)
    await page.getByRole('button', { name: 'Sign in', exact: true }).click()
  }
  await expect(page).toHaveURL(/\/files/, { timeout: 90_000 })
}

export async function loginForm(page: Page, login = ADMIN.login, password = ADMIN.password): Promise<void> {
  await page.goto('/login')
  await page.getByLabel('Username or email').fill(login)
  await page.getByLabel('Password', { exact: true }).fill(password)
  await page.getByRole('button', { name: 'Sign in', exact: true }).click()
}

type PageData = { props: { folder?: { id: number } } }

export async function rootFolderId(page: Page): Promise<number> {
  await page.goto('/files')
  const data: PageData = await page.evaluate(() => JSON.parse(document.querySelector('script[data-page="app"]')?.textContent ?? '{}'))
  const id = data.props.folder?.id
  if (id === undefined) throw new Error('root folder id missing')
  return id
}

export async function xsrf(page: Page): Promise<string> {
  const cookie = (await page.context().cookies()).find((entry) => entry.name === 'XSRF-TOKEN')
  if (!cookie) throw new Error('no XSRF cookie')
  return decodeURIComponent(cookie.value)
}

export async function endSignIn(page: Page) {
  const ended = await page.request.post('/logout', { headers: { 'x-xsrf-token': await xsrf(page) }, maxRedirects: 0 })
  expect(ended.status()).toBeLessThan(400)
}

export type Person = { login: string; name: string; password: string }

export async function createPerson(admin: APIRequestContext, person: Person): Promise<void> {
  const token = (await admin.storageState()).cookies.find((entry) => entry.name === 'XSRF-TOKEN')?.value
  if (!token) throw new Error('no XSRF cookie')
  const headers = { 'X-XSRF-TOKEN': decodeURIComponent(token), Accept: 'application/json' }
  const create = () =>
    admin.post('/admin/users', {
      headers,
      data: { username: person.login, displayName: person.name, email: null, password: person.password, isAdmin: false, quotaBytes: null },
      maxRedirects: 0,
    })
  const first = await create()
  if (first.status() !== 422 || !(await first.text()).includes('confirmation_required')) {
    expect(first.status(), await first.text()).toBeLessThan(400)
    return
  }
  const confirmed = await admin.post('/account/security/confirm', { headers, data: { currentPassword: ADMIN.password } })
  expect(confirmed.status(), await confirmed.text()).toBe(204)
  const second = await create()
  expect(second.status(), await second.text()).toBeLessThan(400)
}

export async function makeFolder(page: Page, parentId: number, name: string): Promise<number> {
  const token = await xsrf(page)
  const created = await page.request.post('/files/folders', {
    data: { parentId, name },
    headers: { 'X-XSRF-TOKEN': token, 'X-Inertia': 'true', Accept: 'text/html, application/xhtml+xml' },
    maxRedirects: 0,
  })
  expect([200, 302, 303]).toContain(created.status())
  const listing = await page.request.get(`/files/folders/${parentId}/children`, { headers: { Accept: 'application/json', 'X-XSRF-TOKEN': token } })
  expect(listing.ok()).toBe(true)
  const body: { entries: { id: number; name: string; isDir: boolean }[] } = await listing.json()
  const folder = body.entries.find((entry) => entry.isDir && entry.name === name)
  if (!folder) throw new Error(`folder ${name} not found`)
  return folder.id
}

export async function putFile(page: Page, parentId: number, name: string, body: string | Buffer, mime = 'text/plain', replace = false): Promise<void> {
  const response = await page.request.put(`/files?parentId=${parentId}&name=${encodeURIComponent(name)}&modifiedAt=${Math.floor(Date.now() / 1000)}${replace ? '&onConflict=replace' : ''}`, {
    data: typeof body === 'string' ? Buffer.from(body) : body,
    headers: { 'X-XSRF-TOKEN': await xsrf(page), 'Content-Type': mime, Accept: 'application/json' },
  })
  expect(response.status(), await response.text()).toBeLessThan(300)
}

export const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==',
  'base64',
)

export function row(page: Page, name: string | RegExp): Locator {
  return page.getByRole('row', { name })
}

export async function openFolder(page: Page, name: string): Promise<void> {
  await row(page, name).dblclick()
  await expect(page.getByRole('navigation', { name: 'Folder path' }).locator('[aria-current="page"]').filter({ hasText: name })).toBeVisible()
}

export async function seedWorkspace(page: Page, label: string): Promise<{ folderId: number; name: string }> {
  const root = await rootFolderId(page)
  const name = unique(label)
  const folderId = await makeFolder(page, root, name)
  await putFile(page, folderId, 'notes.txt', 'Quarterly notes\nline two\n')
  await putFile(page, folderId, 'budget.csv', 'a,b\n1,2\n', 'text/csv')
  await putFile(page, folderId, 'photo.png', PNG, 'image/png')
  await makeFolder(page, folderId, 'Contracts')
  return { folderId, name }
}
