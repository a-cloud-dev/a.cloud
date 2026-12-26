import { loadavg } from 'node:os'
import type { Page } from '@playwright/test'

export type Stats = { runs: number; median: number; p95: number; max: number }

export function stats(samples: readonly number[]): Stats {
  const sorted = [...samples].sort((a, b) => a - b)
  const at = (share: number) => Math.round((sorted[Math.max(0, Math.ceil(share * sorted.length) - 1)] ?? Number.NaN) * 10) / 10
  return { runs: sorted.length, median: at(0.5), p95: at(0.95), max: at(1) }
}

export const print = (project: string, name: string, samples: readonly number[]): void =>
  console.log(`MEASURE ${project} ${name} ${JSON.stringify(stats(samples))} load ${loadavg()[0]?.toFixed(0)}`)

export type Wanted = { selector: string; text?: string }

export const painted = (page: Page, wanted: Wanted): Promise<number> =>
  page.evaluate(
    ({ selector, text }) =>
      new Promise<number>((resolve) => {
        const there = () => [...document.querySelectorAll(selector)].some((element) => text === undefined || element.textContent === text)
        const done = () => requestAnimationFrame(() => setTimeout(() => resolve(performance.now()), 0))
        if (there()) return done()
        const observer = new MutationObserver(() => {
          if (!there()) return
          observer.disconnect()
          done()
        })
        observer.observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true })
      }),
    wanted,
  )

export async function recordResponses(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const answered: number[] = []
    Object.assign(window, { answered })
    const send = XMLHttpRequest.prototype.send
    XMLHttpRequest.prototype.send = function (body) {
      this.addEventListener('load', () => {
        if (this.getResponseHeader('x-inertia') === 'true') answered.push(performance.now())
      })
      send.call(this, body)
    }
  })
}

export async function visit(page: Page, link: string, wanted: Wanted): Promise<number> {
  await page.evaluate(() => addEventListener('click', (event) => Object.assign(window, { clicked: event.timeStamp }), { capture: true, once: true }))
  await page.evaluate('window.answered.length = 0')
  const shown = page.evaluate(
    ({ selector, text }) =>
      new Promise<number>((resolve) => {
        const there = () => [...document.querySelectorAll(selector)].some((element) => text === undefined || element.textContent === text)
        const observer = new MutationObserver(() => {
          if (!there()) return
          observer.disconnect()
          requestAnimationFrame(() => setTimeout(() => resolve(performance.now()), 0))
        })
        observer.observe(document.body, { childList: true, subtree: true, characterData: true })
      }),
    wanted,
  )
  await page.getByRole('link', { name: link, exact: true }).first().dispatchEvent('click')
  const end = await shown
  const answered: number[] = await page.evaluate('window.answered')
  const last = answered.at(-1) ?? (await page.evaluate<number>('window.clicked'))
  return end - last
}
