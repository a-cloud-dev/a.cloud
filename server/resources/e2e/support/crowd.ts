import type { Page } from '@playwright/test'

const NOWHERE = '/files/nowhere-to-be-found'
const CALENDAR = '"installedApps":[{"id":"calendar","name":"Calendar"}],"error"'

type Trouble = { status: number; busy?: boolean }
type Crowd = { asked: string[]; leaves: () => void }

export async function crowd(page: Page, address: string, trouble: Trouble = { status: 503, busy: true }): Promise<Crowd> {
  const asked: string[] = []
  let isThere = true
  await page.route((url) => url.pathname === address, async (route) => {
    const headers = route.request().headers()
    if (headers.purpose !== 'prefetch' && !headers['x-inertia-partial-component']) asked.push(route.request().method())
    if (!isThere) return route.continue()
    const missing = await route.fetch({ url: new URL(NOWHERE, route.request().url()).href })
    const told = (await missing.text())
      .replace(/"installedApps":\[\],/, '')
      .replace(/"error":\{[^}]*\}/, `"error":${JSON.stringify({ message: '', ...trouble })}`)
      .replace('"error"', CALENDAR)
      .replaceAll(new RegExp(NOWHERE.replaceAll('/', '(?:/|\\\\/|\\\\u002f)'), 'gi'), address)
    await route.fulfill({ response: missing, status: trouble.status, body: told })
  })
  return { asked, leaves: () => void (isThere = false) }
}
