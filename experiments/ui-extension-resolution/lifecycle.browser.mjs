import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { createServer } from 'node:http'

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
const modules = await Promise.all(['lifecycle.mjs', 'resolve.mjs'].map(async name =>
  ['/' + name, await readFile(new URL(name, import.meta.url))]))
const routes = new Map(modules)
const server = createServer((request, response) => {
  if (request.url === '/') {
    response.writeHead(200, { 'content-type': 'text/html' })
      .end('<!doctype html><meta charset="utf-8"><section id="old"></section><section id="new"></section>')
  } else if (routes.has(request.url)) {
    response.writeHead(200, { 'content-type': 'text/javascript' }).end(routes.get(request.url))
  } else {
    response.writeHead(404).end()
  }
})
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
let browser
try {
  browser = await chromium.launch({ executablePath: process.env.E2E_CHROMIUM,
    args: process.env.E2E_LOW_MEMORY ? ['--single-process', '--no-zygote', '--disable-gpu'] : [] })
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  await page.goto(`http://127.0.0.1:${server.address().port}/`)
  await page.evaluate(async () => {
    const { createExtensionLifecycle, mountExtensionPoint } = await import('/lifecycle.mjs')
    const policy = { allowed: true }
    const registry = createExtensionLifecycle(() => policy.allowed)
    const request = { tenant: 'demo', owner: 'work-summary', contextSchema: 'fixture:task@1.0.0',
      slot: 'task.overview', context: { taskRef: 'T-1' } }
    const unmount = mountExtensionPoint(registry, document.querySelector('#old'), { ...request, version: '1.0.0' })
    mountExtensionPoint(registry, document.querySelector('#new'), { ...request, version: '2.0.0' })
    window.proof = { registry, policy, unmount }
  })

  const requests = []
  page.on('request', request => requests.push(request.url()))
  const activate = (record) => page.evaluate(record => window.proof.registry.activate(record), record)
  const deactivate = (record) => page.evaluate(record => window.proof.registry.deactivate(record), record)
  const point = { slot: 'task.overview', contextSchema: 'fixture:task@1.0.0', renderer: 'badge@1.0.0' }
  const owner = (version, generation) => ({ tenant: 'demo', plugin: 'work-summary', generation,
    manifest: { id: 'work-summary', extensionPoints: [{ ...point, version, contextFields: { taskRef: 'string' } }] } })
  const contributor = (version, generation, badge) => ({ tenant: 'demo', plugin: 'review-tools', generation,
    manifest: { id: 'review-tools', contributions: [{ ...point, version, owner: 'work-summary', id: 'badge', badge }] } })
  const visible = async (old, next) => {
    assert.equal(await page.locator('#old').innerText(), old)
    assert.equal(await page.locator('#new').innerText(), next)
  }
  await visible('', '')
  assert.equal(await activate(contributor('1.0.0', 1, 'Ready')), true)
  await visible('', '')
  assert.equal(await activate(owner('1.0.0', 1)), true)
  await visible('Ready', '')
  assert.equal(await activate(owner('2.0.0', 2)), true)
  await visible('', '')
  const label = '<img src="/not-a-rendered-asset">'
  assert.equal(await activate(contributor('2.0.0', 2, label)), true)
  await visible('', label)
  assert.equal(await page.locator('img').count(), 0)
  assert.deepEqual(requests, [])

  await page.evaluate(() => { window.proof.policy.allowed = false; window.proof.registry.refresh() })
  await visible('', '')
  await page.evaluate(() => { window.proof.policy.allowed = true; window.proof.registry.refresh() })
  await visible('', label)
  assert.equal(await deactivate({ tenant: 'demo', plugin: 'review-tools', generation: 3 }), true)
  await visible('', '')
  assert.equal(await activate(contributor('2.0.0', 2, 'Stale')), false)
  assert.equal(await activate(contributor('2.0.0', 4, 'Current')), true)
  await visible('', 'Current')
  assert.equal(await deactivate({ tenant: 'demo', plugin: 'work-summary', generation: 3 }), true)
  await visible('', '')
  await page.evaluate(() => window.proof.unmount())
  assert.equal(await activate(owner('1.0.0', 4)), true)
  assert.equal(await activate(contributor('1.0.0', 5, 'Unmounted')), true)
  await visible('', '')
  assert.deepEqual(errors, [])
  console.log('Dynamic UI slot lifecycle passed in Chromium; one page, exact versions, text-only rendering and revocation.')
} finally {
  await browser?.close()
  await new Promise(resolve => server.close(resolve))
}
