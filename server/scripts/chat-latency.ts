import { chromium, type Page } from '@playwright/test'
import { fillRoom } from '../resources/e2e/support/longRoom.ts'

const base = process.env.BASE_URL ?? 'http://localhost:4020'
const login = process.env.E2E_LOGIN ?? 'admin'
const password = process.env.E2E_PASSWORD ?? 'correct-horse-battery-staple'
const wanted = Number(process.env.MESSAGES ?? 1000)
const keys = Number(process.env.KEYS ?? 200)
const spelling = process.env.SPELLCHECK !== 'off'
const slowdown = Number(process.env.SLOWDOWN ?? 1)

type Sample = { drawn: number; work: number }

const at = (values: number[], share: number): number => [...values].sort((a, b) => a - b)[Math.min(values.length - 1, Math.floor(values.length * share))] ?? 0
const share = (values: number[], limit: number): string => `${((values.filter((value) => value <= limit).length / values.length) * 100).toFixed(1)} %`
const ms = (value: number): string => `${value.toFixed(1)} ms`

async function signIn(page: Page): Promise<void> {
  await page.goto(`${base}/login`)
  if (page.url().includes('/setup')) {
    await page.getByLabel('Full name').fill('Ada Admin')
    await page.getByLabel('Username').fill(login)
    await page.getByLabel('Password', { exact: true }).fill(password)
    await page.getByLabel('Confirm password').fill(password)
    await page.getByRole('button', { name: 'Create account' }).click()
  } else {
    await page.getByLabel('Username or email').fill(login)
    await page.getByLabel('Password', { exact: true }).fill(password)
    await page.getByRole('button', { name: 'Sign in', exact: true }).click()
  }
  await page.waitForURL(/\/(files|home)/)
}

async function seed(page: Page): Promise<string> {
  const cookie = (await page.context().cookies()).find((entry) => entry.name === 'XSRF-TOKEN')
  const response = await page.request.post(`${base}/chat/rooms`, {
    data: { name: `Latency ${Date.now()}`, topic: '', members: [], direct: false },
    headers: { 'X-XSRF-TOKEN': decodeURIComponent(cookie?.value ?? '') },
    maxRedirects: 0,
  })
  const room = decodeURIComponent((response.headers().location ?? '').replace(/^.*\/chat\//, ''))
  fillRoom(room, wanted)
  return room
}

async function typing(page: Page): Promise<Sample[]> {
  await page.evaluate(() => {
    const samples: { drawn: number; work: number }[] = []
    Object.assign(window, { samples })
    const field = document.querySelector('[data-slot="auto-textarea"]')
    field?.addEventListener('keydown', (event) => {
      const started = performance.now()
      const handled = new MessageChannel()
      let handling = 0
      handled.port1.onmessage = () => (handling = performance.now() - started)
      handled.port2.postMessage(0)
      requestAnimationFrame(() => {
        const frame = performance.now()
        const drawn = new MessageChannel()
        drawn.port1.onmessage = () => {
          const now = performance.now()
          samples.push({ drawn: now - event.timeStamp, work: handling + (now - frame) })
        }
        drawn.port2.postMessage(0)
      })
    })
  })
  if (!spelling) await page.locator('[data-slot="auto-textarea"]').evaluate((field) => field.setAttribute('spellcheck', 'false'))
  await page.getByRole('textbox', { name: 'Message', exact: true }).click()
  for (let index = 0; index < keys; index += 1) await page.keyboard.press(index % 6 === 5 ? 'Space' : 'abcdefghij'.charAt(index % 10), { delay: 5 }).then(() => page.waitForTimeout(37 + (index % 9)))
  return page.evaluate(() => Reflect.get(window, 'samples'))
}

async function scrolling(page: Page): Promise<number[]> {
  const list = page.locator('[role="log"]')
  const box = await list.boundingBox()
  if (!box) throw new Error('no list')
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await page.evaluate(() => {
    const frames: number[] = []
    Object.assign(window, { drawnFrames: frames, recording: true })
    let last = performance.now()
    const tick = (): void => {
      const now = performance.now()
      frames.push(now - last)
      last = now
      if (Reflect.get(window, 'recording')) requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })
  for (let step = 0; step < 240; step += 1) {
    await page.mouse.wheel(0, step < 120 ? -300 : 300)
    await page.waitForTimeout(16)
  }
  return page.evaluate((): number[] => {
    Object.assign(window, { recording: false })
    return Reflect.get(window, 'drawnFrames')
  })
}

const browser = await chromium.launch(process.env.E2E_CHROMIUM ? { executablePath: process.env.E2E_CHROMIUM, args: ['--no-sandbox'] } : {})
const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, locale: 'en-US' })
await signIn(page)
const room = await seed(page)
const cdp = await page.context().newCDPSession(page)
if (slowdown > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: slowdown })
const opened = Date.now()
await page.goto(`${base}/chat/${room}?window=1000`)
await page.locator('[data-message]').last().waitFor()
const shown = Date.now() - opened
await page.waitForTimeout(1500)
const counts = await page.evaluate(() => ({ rows: document.querySelectorAll('[data-message]').length, nodes: document.querySelectorAll('*').length, loaded: JSON.parse(document.querySelector('script[data-page="app"]')?.textContent ?? '{}').props.chat.room.messages.length }))
const samples = await typing(page)
const drawn = samples.map((sample) => sample.drawn)
const work = samples.map((sample) => sample.work)
const frames = (await scrolling(page)).slice(1)
console.log(JSON.stringify({ room, slowdown, spelling, opened: shown, ...counts, keys: samples.length }))
console.log(`key to frame drawn: median ${ms(at(drawn, 0.5))}, 95th ${ms(at(drawn, 0.95))}, worst ${ms(Math.max(...drawn))}, within 16 ms ${share(drawn, 16)}`)
console.log(`main thread work per key: median ${ms(at(work, 0.5))}, 95th ${ms(at(work, 0.95))}, worst ${ms(Math.max(...work))}, within 16 ms ${share(work, 16)}`)
console.log(`scrolling: ${frames.length} frames, median ${ms(at(frames, 0.5))}, 95th ${ms(at(frames, 0.95))}, worst ${ms(Math.max(...frames))}, within 17 ms ${share(frames, 17)}, over 50 ms ${frames.filter((frame) => frame > 50).length}`)
await browser.close()
