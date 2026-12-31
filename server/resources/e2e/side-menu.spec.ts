import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { expect, test } from './fixtures'

const HELD_BACK_MS = 1500
const MANIFEST = resolve(import.meta.dirname, '../../public/build/manifest.json')
const AREAS = [
  { address: '/admin/managers', script: 'admin/light.ts', entry: 'Groups' },
  { address: '/files', script: 'files/shellParts.ts', entry: 'Trash' },
  { address: '/store', script: 'store/shellParts.ts', entry: 'Installed' },
  { address: '/account', script: 'account/light.ts', entry: 'Security' },
]

for (const { address, script, entry } of AREAS) {
  test(`the side menu of ${address} stands as soon as its page, also when its script is slow`, async ({ page }) => {
    const { [`resources/js/features/${script}`]: built } = JSON.parse(readFileSync(MANIFEST, 'utf8'))
    let asked = 0
    await page.route(`**/${built.file}`, async (route) => {
      asked += 1
      await new Promise((done) => setTimeout(done, HELD_BACK_MS))
      await route.continue()
    })
    await page.goto(address, { waitUntil: 'commit' })
    await expect(page.getByRole('main')).toBeVisible()
    expect(await page.getByRole('link', { name: entry, exact: true }).first().isVisible(), 'the menu stands with the page').toBe(true)
    expect(asked).toBeGreaterThan(0)
  })
}
