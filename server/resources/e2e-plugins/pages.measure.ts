import { expect, type Page, test } from '@playwright/test'
import { enter } from './shell.ts'
import { painted, print, recordResponses, visit } from './timing.ts'

const RUNS = 12
const NAVIGATION_END = "performance.getEntriesByType('navigation')[0].responseEnd"

test.beforeEach(async ({ page }) => {
  await recordResponses(page)
  await enter(page)
})

const arm = (page: Page, to: string) => page.request.get(`/__mock/plugins/next?to=${encodeURIComponent(to)}`)
const note = { selector: 'a[href="/apps/notes/1"]' }
const core = { selector: 'h1', text: 'Security' }

test('first and later view after the response', async ({ page }, info) => {
  const cold: number[] = []
  const warm: number[] = []
  const coreCold: number[] = []
  const coreWarm: number[] = []
  for (let run = 0; run < RUNS; run++) {
    for (const [first, later, armed] of [
      [cold, warm, true],
      [coreCold, coreWarm, false],
    ] as const) {
      await page.mouse.move(0, 0)
      await page.goto('/account')
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
      for (const [samples, link, title] of [
        [first, 'Security', 'Security'],
        [later, 'Devices', 'Connect a device'],
      ] as const) {
        if (armed) await arm(page, '/apps/notes')
        samples.push(await visit(page, link, armed ? note : { selector: 'h1', text: title }))
        await page.mouse.move(0, 0)
        await page.goBack()
        await expect(page.getByRole('heading', { name: 'Personal info', level: 1 })).toBeVisible()
      }
    }
  }
  print(info.project.name, 'plugin first view after response', cold)
  print(info.project.name, 'core first view after response', coreCold)
  print(info.project.name, 'plugin later view after response', warm)
  print(info.project.name, 'core later view after response', coreWarm)
})

test('full load of a deep link after the document', async ({ page }, info) => {
  for (const [name, path, wanted] of [
    ['plugin', '/apps/notes', note],
    ['core', '/account/security', core],
  ] as const) {
    const samples: number[] = []
    for (let run = 0; run < RUNS; run++) {
      await page.goto(path, { waitUntil: 'commit' })
      await page.waitForSelector('#app > *', { state: 'attached' })
      const end = await painted(page, wanted)
      samples.push(end - (await page.evaluate<number>(NAVIGATION_END)))
    }
    print(info.project.name, `${name} full load, document to content`, samples)
  }
})

async function keys(page: Page, count: number): Promise<{ frame: number[]; applied: number[] }> {
  await page.evaluate(() => {
    const samples: number[] = []
    const applied: number[] = []
    Object.assign(window, { samples, applied })
    let pressed = 0
    addEventListener('input', () => applied.push(performance.now() - pressed))
    addEventListener(
      'keydown',
      (event) => {
        const at = event.timeStamp
        pressed = at
        requestAnimationFrame(() => setTimeout(() => samples.push(performance.now() - at), 0))
      },
      { capture: true },
    )
  })
  for (let key = 0; key < count; key++) {
    await page.keyboard.press('a')
    await page.waitForTimeout(23)
  }
  await page.waitForTimeout(100)
  return page.evaluate('({ frame: window.samples, applied: window.applied })')
}

test('key press to painted value', async ({ page }, info) => {
  for (const [name, path, label] of [
    ['plugin field', '/apps/notes', 'Title'],
    ['core field', '/account', 'Full name'],
  ] as const) {
    await page.goto(path)
    const field = page.getByRole('textbox', { name: label }).first()
    await field.click()
    await page.keyboard.press('End')
    const samples = await keys(page, 120)
    await expect(field).toHaveValue(/a{100}/)
    print(info.project.name, `key to next frame, ${name}`, samples.frame)
    print(info.project.name, `key to value in the DOM, ${name}`, samples.applied)
  }
})

test('button press through the worker to a painted dialog', async ({ page }, info) => {
  await page.goto('/apps/showcase/1')
  const samples: number[] = []
  for (let run = 0; run < RUNS; run++) {
    const button = page.getByRole('button', { name: 'Delete' })
    await expect(button).toBeVisible()
    const shown = page.evaluate(
      () =>
        new Promise<number>((resolve) => {
          let at = 0
          addEventListener('click', (event) => (at = event.timeStamp), { capture: true, once: true })
          const observer = new MutationObserver(() => {
            if (!document.querySelector('[role=dialog]')) return
            observer.disconnect()
            requestAnimationFrame(() => setTimeout(() => resolve(performance.now() - at), 0))
          })
          observer.observe(document.body, { childList: true, subtree: true })
        }),
    )
    await button.click()
    samples.push(await shown)
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toHaveCount(0)
  }
  print(info.project.name, 'press to dialog painted', samples)
})

const watchLong = (page: Page) =>
  page.evaluate(() => {
    const long: number[] = []
    Object.assign(window, { long })
    if (PerformanceObserver.supportedEntryTypes.includes('longtask')) new PerformanceObserver((list) => long.push(...list.getEntries().map((entry) => entry.duration))).observe({ type: 'longtask' })
  })

async function dropPainted(page: Page, title: string, trigger: 'keydown' | 'drop'): Promise<() => Promise<number>> {
  await page.evaluate(
    ([wanted, type]) => {
      const painted = new Promise<number>((resolve) => {
        const target = () => [...document.querySelectorAll('ul[aria-label="In progress"] li')].some((item) => item.textContent?.startsWith(wanted))
        addEventListener(
          type,
          (event) => {
            const at = event.timeStamp
            const check = () => (target() ? requestAnimationFrame(() => setTimeout(() => resolve(performance.now() - at), 0)) : requestAnimationFrame(check))
            queueMicrotask(check)
          },
          { capture: true, once: true },
        )
      })
      Object.assign(window, { painted })
    },
    [title, trigger] as const,
  )
  return () => page.evaluate<number>('window.painted')
}

for (const count of [300, 1000]) {
  test(`board with ${count} cards`, async ({ page }, info) => {
    test.setTimeout(600_000)
    const first: number[] = []
    for (let run = 0; run < RUNS; run++) {
      await page.goto(`/apps/showcase/board?cards=${count}`, { waitUntil: 'commit' })
      await page.waitForSelector('#app > *', { state: 'attached' })
      const end = await painted(page, { selector: '[data-slot="board-head"]', text: `Done${count / 4}` })
      first.push(end - (await page.evaluate<number>(NAVIGATION_END)))
    }
    print(info.project.name, `board ${count} full load to cards`, first)
    await watchLong(page)
    const keyboard: number[] = []
    const pointer: number[] = []
    for (let run = 0; run < RUNS; run++) {
      const held = `Card ${1 + run * 4}:`
      await page.getByRole('button', { name: new RegExp(`^${held}`) }).focus()
      await page.keyboard.press('Space')
      await page.keyboard.press('ArrowRight')
      await expect(page.getByRole('status')).toContainText('In progress')
      const done = await dropPainted(page, held, 'keydown')
      await page.keyboard.press('Space')
      keyboard.push(await done())
      await page.waitForTimeout(700)
    }
    for (let run = 0; run < RUNS; run++) {
      const dragged = `Card ${3 + run * 4}:`
      const done = await dropPainted(page, dragged, 'drop')
      await page.getByRole('button', { name: new RegExp(`^${dragged}`) }).dragTo(page.locator('ul[aria-label="In progress"] li').first(), { targetPosition: { x: 20, y: 5 } })
      pointer.push(await done())
      await page.waitForTimeout(700)
    }
    print(info.project.name, `board ${count} keyboard drop to paint`, keyboard)
    print(info.project.name, `board ${count} pointer drop to paint`, pointer)
    const long: number[] = await page.evaluate('window.long')
    console.log(`MEASURE ${info.project.name} board ${count} long tasks ${info.project.name === 'chromium' ? `${long.length} max ${Math.round(Math.max(0, ...long))}` : 'not supported'}`)
    await expect(page.getByRole('alert')).toHaveCount(0)
  })
}

type Measured = { told: [number, number][]; delays: number[] }

test('typing in a surface to the painted bar of its file', async ({ page }, info) => {
  const until: number[] = []
  const delays = { told: Array<number>(), quiet: Array<number>() }
  for (const kind of ['told', 'quiet', 'told', 'quiet', 'told', 'quiet'] as const) {
    await page.goto(`/apps/easel/letter${kind === 'quiet' ? '?quiet=1' : ''}`)
    const inside = page.frameLocator('iframe[title="Letter"]')
    await inside.getByRole('textbox').click()
    await page.evaluate(() => {
      const seen: { [count: string]: number } = {}
      Object.assign(window, { seen })
      const bar = document.querySelector('[data-slot="file-bar"]')
      const look = () => {
        const count = [...(bar?.querySelectorAll('button') ?? [])].map((button) => button.textContent ?? '').find((text) => /^\d+$/.test(text))
        if (count === undefined || seen[count] !== undefined) return
        seen[count] = Number.NaN
        requestAnimationFrame(() => setTimeout(() => (seen[count] = performance.timeOrigin + performance.now()), 0))
      }
      if (bar) new MutationObserver(look).observe(bar, { childList: true, subtree: true, characterData: true })
    })
    await page.keyboard.type('a letter of sixty characters is typed here without one pause', { delay: 40 })
    await page.waitForTimeout(300)
    const measured = await inside.locator('body').evaluate<Measured, HTMLElement>('globalThis.measured')
    const seen = await page.evaluate<Record<string, number>>('window.seen')
    delays[kind].push(...measured.delays)
    const first = new Map([...measured.told].reverse())
    until.push(...[...first].flatMap(([count, at]) => (seen[count] === undefined ? [] : [seen[count] - at])))
  }
  print(info.project.name, 'state change in the surface to painted bar', until)
  print(info.project.name, 'key to paint in the surface, bar follows', delays.told)
  print(info.project.name, 'key to paint in the surface, bar quiet', delays.quiet)
  expect(until.length).toBeGreaterThan(100)
})
