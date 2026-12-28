import { expect, type Frame, type Page } from '@playwright/test'

type Put = Record<string, number[]>
type Store = {
  get: (names: string[]) => Promise<(Uint8Array | undefined)[]>
  keys: (prefix?: string) => Promise<string[]>
  change: (change: { put?: Record<string, Uint8Array> | Map<string, Uint8Array>; delete?: string[] }) => Promise<void>
  clear: () => Promise<void>
  beforeSignOut: (sentence: string | null) => Promise<void>
  lock: <Answer>(name: string, work: () => Promise<Answer>) => Promise<Answer>
}
declare global {
  interface Window {
    surface: { store: Store }
  }
}

export async function openVault(page: Page, address = '/apps/easel/vault'): Promise<Frame> {
  await page.goto(address)
  return vaultOf(page)
}

export async function vaultOf(page: Page, title = 'Drawing'): Promise<Frame> {
  await expect(page.frameLocator(`iframe[title="${title}"]`).getByText('The vault is ready')).toBeVisible()
  const frame = page.frames().find((one) => one.url().includes('/plugin-surface/'))
  if (!frame) throw new Error('no surface')
  return frame
}

const codeOf = `(work) => work().then((value) => ({ value }), (cause) => ({ code: cause.code ?? cause.message }))`
const said = (frame: Frame, work: string): Promise<{ value?: unknown; code?: string }> => frame.evaluate(`(${codeOf})(async () => { const store = window.surface.store; ${work} })`)

export const put = (frame: Frame, values: Put, gone: string[] = []) => said(frame, `const values = ${JSON.stringify(Object.entries(values))}; await store.change({ put: new Map(values.map(([name, bytes]) => [name, new Uint8Array(bytes)])), delete: ${JSON.stringify(gone)} }); return 'kept'`)
export const get = (frame: Frame, names: string[]) => said(frame, `return (await store.get(${JSON.stringify(names)})).map((value) => value === undefined ? null : [...value])`)
export const keys = (frame: Frame, prefix = '') => said(frame, `return store.keys(${JSON.stringify(prefix)})`)
export const clear = (frame: Frame) => said(frame, `await store.clear(); return 'cleared'`)
export const act = said
export const saying = (frame: Frame, sentence: string | null) => said(frame, `await store.beforeSignOut(${JSON.stringify(sentence)}); return 'said'`)

export const steer = async (page: Page, query: string): Promise<{ asked: number }> => (await page.request.get(`/__mock/device?${query}`)).json()

export const heldIn = (page: Page): Promise<{ stores: number; values: number; bound: number; usage: number }> =>
  page.evaluate(
    () =>
      new Promise((resolve, reject) => {
        const request = indexedDB.open('acloud-device')
        request.onerror = () => reject(request.error)
        request.onsuccess = () => {
          const parts = ['stores', 'values', 'bound', 'usage']
          if (request.result.objectStoreNames.length === 0) {
            request.result.close()
            return resolve({ stores: 0, values: 0, bound: 0, usage: 0 })
          }
          const reading = request.result.transaction(parts)
          const counts = parts.map((part) => reading.objectStore(part).count())
          reading.oncomplete = () => {
            request.result.close()
            const [stores = 0, values = 0, bound = 0, usage = 0] = counts.map((count) => count.result)
            resolve({ stores, values, bound, usage })
          }
        }
      }),
  )

const boundTo = (page: Page): Promise<string> =>
  page.evaluate(
    () =>
      new Promise((resolve, reject) => {
        const request = indexedDB.open('acloud-device')
        request.onerror = () => reject(request.error)
        request.onsuccess = () => {
          const reading = request.result.transaction('bound').objectStore('bound').getAll()
          reading.onsuccess = () => {
            request.result.close()
            resolve(JSON.stringify(reading.result))
          }
        }
      }),
  )

export async function signInAnew(page: Page, username: string): Promise<void> {
  const before = await boundTo(page)
  await signInAs(page, username)
  await expect.poll(() => boundTo(page)).not.toBe(before)
}

export const EMPTY = { stores: 0, values: 0, bound: 0, usage: 0 }

export async function signOut(page: Page): Promise<void> {
  await page.getByRole('button', { name: /Anna Weber|Ben Keller/ }).first().click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()
}

export async function signInAs(page: Page, username: string): Promise<void> {
  await page.goto('/login')
  await page.getByLabel('Username or email').fill(username)
  await page.getByLabel('Password', { exact: true }).fill('admin')
  await page.getByRole('button', { name: 'Sign in', exact: true }).press('Enter')
  await expect(page).toHaveURL(/\/files/)
}
