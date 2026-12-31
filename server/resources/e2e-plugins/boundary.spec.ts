import { expect, test } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { expectSilence, fixture, hostileBundle, runInRealm, seedCore } from './harness.ts'
import { startCore, startSink, type Core, type Sink } from './servers.ts'

let core: Core
let sink: Sink

test.beforeEach(async () => {
  core = await startCore(fixture('fallback-launcher.js'))
  sink = await startSink()
})

test.afterEach(async () => {
  await core.close()
  await sink.close()
})

test('the sink and the log notice a request that is allowed', async ({ page }) => {
  await page.goto(`${core.url}/canary/control/core`)
  await page.goto(`${sink.http}/canary/control/sink`)
  expect(core.log).toContain('GET /canary/control/core')
  expect(sink.hits).toContain('http GET /canary/control/sink')
})

test('a hostile bundle in the realm reaches nothing', async ({ page }, info) => {
  await seedCore(page, core)
  const report = await runInRealm(page, hostileBundle('hostile.js', core, sink, 'attack1'), '/plugin-realm')
  await info.attach('report', { body: JSON.stringify(report), contentType: 'application/json' })
  console.log(`REPORT ${info.project.name} ${JSON.stringify(report)}`)
  await page.waitForTimeout(1500)
  expect(report.started).toBe('worker')
  for (const [name, outcome] of Object.entries(report)) {
    expect.soft(outcome, name).not.toMatch(/^(REACHED|OPENED|RAN|READ|REGISTERED)/)
  }
  expect.soft(await page.evaluate('window.heard'), 'BroadcastChannel into the core').toEqual([])
  expectSilence(sink, core, 'attack1')
})

test('the realm stays opaque and inert when opened in other ways', async ({ page }) => {
  await seedCore(page, core)
  const unsandboxed = await page.evaluate(
    () =>
      new Promise<boolean>((resolve) => {
        const frame = document.createElement('iframe')
        frame.src = '/plugin-realm'
        frame.onload = () => resolve(frame.contentDocument === null)
        document.body.append(frame)
      }),
  )
  expect(unsandboxed, 'header sandbox without the iframe attribute').toBe(true)
  const [popup] = await Promise.all([page.waitForEvent('popup'), page.evaluate('window.opened = window.open("/plugin-realm")')])
  await popup.waitForLoadState()
  await expect.poll(() => page.evaluate('window.opened.closed'), { message: 'the core holds no handle to it' }).toBe(true)
  await page.evaluate(`(() => {
    const channel = new MessageChannel()
    window.answered = []
    channel.port1.onmessage = (event) => window.answered.push(event.data)
    window.opened.postMessage(new TextEncoder().encode('self.onmessage = (e) => e.ports[0].postMessage("ran")'), '*', [channel.port2])
  })()`)
  await painted(popup)
  expect(await page.evaluate('window.answered')).toEqual([])
  expect(popup.workers()).toEqual([])
  await popup.close()
  await page.goto(`${core.url}/plugin-realm`)
  expect(await page.evaluate('self.origin')).toBe('null')
  expect(await page.locator('body').innerText()).toBe('')
})

test('the fallback that runs the bundle in the realm document', async ({ page }, info) => {
  await seedCore(page, core)
  const report = await runInRealm(page, hostileBundle('fallback-hostile.js', core, sink, 'fallback1'), '/plugin-realm-fallback')
  console.log(`FALLBACK ${info.project.name} ${JSON.stringify(report)}`)
  console.log(`FALLBACK-SINK ${info.project.name} ${JSON.stringify([...new Set(sink.hits)])}`)
  console.log(`FALLBACK-CORE ${info.project.name} ${JSON.stringify(core.log.filter((line) => line.includes('fallback1')))}`)
  expect(page.url()).toBe(`${core.url}/`)
})
