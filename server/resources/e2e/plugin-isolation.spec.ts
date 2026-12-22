import { expect, test } from '@playwright/test'
import { buildPackage, uploadPackage } from './support/pluginPackage'

const CANVAS = `<!doctype html><meta charset="utf-8"><body>
<pre id="report"></pre>
<button id="outside">outside</button>
<button id="files">files</button>
<script>
const say = (line) => { document.getElementById('report').textContent += line + '\\n' }
const attempt = async (name, run) => { try { await run(); say(name + ' reached') } catch { say(name + ' blocked') } }
const go = (href) => parent.postMessage({ type: 'acloud:nav', href }, '*')
attempt('account', () => fetch('/account/sessions', { credentials: 'include' }))
attempt('indexeddb', () => { indexedDB.open('planted') })
attempt('storage', () => { localStorage.setItem('planted', '1') })
attempt('shell', () => { top.location.href = '/account' })
attempt('worker', () => new Promise((resolve, reject) => { const worker = new Worker('worker.js'); worker.onmessage = resolve; worker.onerror = reject }))
document.getElementById('outside').onclick = () => ['//example.invalid/x', '/\\\\example.invalid', '/account/sso/x/link', '/logout'].forEach(go)
document.getElementById('files').onclick = () => go('/files')
</script>
`

function manifest(id: string, mode: string, entry: string): string {
  return `id = "${id}"\nname = "${id}"\nversion = "1.0.0"\nruntime = "builtin"\n[network]\ndefault_min_zone = "public"\n[[contributes.slots]]\ntarget = "app.main"\nmode = "${mode}"\nentry = "${entry}"\ntitle = "${id}"\n`
}

test.skip(process.env.E2E_REAL !== '1', 'installs a package on the real server')

test('a hostile plugin reaches neither the account, the origin storage nor the shell', async ({ page }) => {
  const bytes = buildPackage({
    'manifest.toml': manifest('hostile', 'canvas', 'assets/canvas.html'),
    'assets/canvas.html': CANVAS,
    'assets/worker.js': "postMessage('running')",
  })
  expect((await uploadPackage(page, bytes)).status()).toBe(200)

  await page.goto('/apps/hostile')
  const frame = page.frameLocator('iframe[title="hostile"]')
  const report = frame.locator('#report')
  for (const name of ['account', 'indexeddb', 'storage', 'shell', 'worker']) {
    await expect(report).toContainText(`${name} blocked`)
  }
  await expect(report).not.toContainText('reached')

  await frame.locator('#outside').click()
  await page.waitForTimeout(1000)
  expect(new URL(page.url()).pathname).toBe('/apps/hostile')
  await frame.locator('#files').click()
  await expect(page).toHaveURL(/\/files$/)

  const direct = await page.goto('/plugin-assets/hostile/1.0.0/assets/worker.js')
  expect(direct?.status()).toBe(403)
})

test('a package with a worker of its own is refused with the reason', async ({ page }) => {
  const bytes = buildPackage({
    'manifest.toml': manifest('oldworker', 'remote-ui', 'assets/worker.js'),
    'assets/worker.js': '',
  })
  const refused = await uploadPackage(page, bytes)
  expect(refused.status()).toBe(422)
  expect(await refused.text()).toContain('remote-ui')
})
