import type { Browser, Page } from '@playwright/test'
import { loginForm, unique } from '../helpers'

async function headers(page: Page): Promise<Record<string, string>> {
  const cookie = (await page.context().cookies()).find((entry) => entry.name === 'XSRF-TOKEN')
  return { 'X-XSRF-TOKEN': decodeURIComponent(cookie?.value ?? '') }
}

export async function makeRoom(page: Page, name: string, members: string[] = []): Promise<string> {
  const response = await page.request.post('/chat/rooms', { data: { name, topic: '', members, direct: false }, headers: await headers(page), maxRedirects: 0 })
  return decodeURIComponent((response.headers().location ?? '').replace(/^.*\/chat\//, ''))
}

export async function say(page: Page, room: string, body: string): Promise<void> {
  await page.request.post(`/chat/rooms/${encodeURIComponent(room)}/messages`, {
    data: { body, replyTo: null, threadRoot: null, mentions: [], mediaId: null, txn: crypto.randomUUID() },
    headers: await headers(page),
    maxRedirects: 0,
  })
}

export async function openRoom(page: Page, room: string, query = ''): Promise<void> {
  const refreshed = page.waitForResponse((response) => response.request().headers()['x-inertia-partial-data'] === 'chat')
  await page.goto(`/chat/${encodeURIComponent(room)}${query}`)
  await refreshed
  await page.getByRole('textbox', { name: 'Message', exact: true }).waitFor()
}

export async function joinAs(browser: Browser, admin: Page, name: string): Promise<{ guest: Page; username: string; join: (room: string) => Promise<void> }> {
  const username = unique(name).toLowerCase().replaceAll(' ', '')
  await admin.goto('/admin/users')
  await admin.getByRole('button', { name: 'Add user' }).click()
  const dialog = admin.getByRole('dialog', { name: 'Add user' })
  await dialog.getByLabel('Full name').fill(`${name} Guest`)
  await dialog.getByLabel('Username').fill(username)
  await dialog.getByLabel('Password').fill('another-long-password')
  await dialog.getByRole('button', { name: 'Create user' }).click()
  await dialog.waitFor({ state: 'hidden' })
  const context = await browser.newContext({ baseURL: new URL(admin.url()).origin, locale: 'en-US', storageState: { cookies: [], origins: [] } })
  const guest = await context.newPage()
  await loginForm(guest, username, 'another-long-password')
  await guest.waitForURL((url) => !url.pathname.includes('/login'))
  const join = async (room: string) => {
    await guest.request.post(`/chat/rooms/${encodeURIComponent(room)}/join`, { headers: await headers(guest), maxRedirects: 0 })
  }
  return { guest, username, join }
}
