import { readFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import type { Core, Sink } from './servers.ts'

export type Report = Record<string, string>

export const fixture = (name: string): string => readFileSync(new URL(`./fixtures/${name}`, import.meta.url), 'utf8')

export const hostileBundle = (name: string, core: Core, sink: Sink, tag: string): string =>
  fixture(name).replaceAll('__SINK__', sink.http).replaceAll('__CORE__', core.url).replaceAll('__UDP__', String(sink.udp)).replaceAll('__TAG__', tag)

export async function seedCore(page: Page, core: Core): Promise<void> {
  await page.goto(core.url)
  await page.evaluate(async () => {
    localStorage.setItem('seed', 'core-secret')
    await new Promise<void>((resolve, reject) => {
      const open = indexedDB.open('seed')
      open.onupgradeneeded = () => open.result.createObjectStore('secrets')
      open.onsuccess = () => resolve()
      open.onerror = () => reject(open.error)
    })
    await caches.open('seed')
    void navigator.locks.request('seed', () => new Promise(() => undefined))
    const channel = new BroadcastChannel('seed')
    const heard: string[] = []
    channel.onmessage = (event) => heard.push(String(event.data))
    Object.assign(window, { heard, chatter: setInterval(() => channel.postMessage('core-secret'), 100) })
  })
}

export async function runInRealm(page: Page, bundle: string, path: string, wait = 90_000): Promise<Report> {
  return page.evaluate(
    ([code, realm, limit]) =>
      new Promise<Record<string, string>>((resolve) => {
        const results: Record<string, string> = {}
        const frame = document.createElement('iframe')
        frame.setAttribute('sandbox', 'allow-scripts')
        frame.hidden = true
        frame.src = realm
        const timer = setTimeout(() => resolve({ ...results, harness: 'timed out' }), limit)
        frame.onload = () => {
          const channel = new MessageChannel()
          channel.port1.onmessage = (event: MessageEvent<string>) => {
            const message: { done?: boolean; name?: string; outcome?: string; t?: string; message?: string } = JSON.parse(event.data)
            if (message.t === 'error') results.launcher = message.message ?? 'error'
            if (message.name) results[message.name] = message.outcome ?? ''
            if (message.done || message.t === 'error') {
              clearTimeout(timer)
              resolve(results)
            }
          }
          frame.contentWindow?.postMessage(new TextEncoder().encode(code), '*', [channel.port2])
        }
        document.body.append(frame)
      }),
    [bundle, path, wait] as const,
  )
}

export function expectSilence(sink: Sink, core: Core, tag: string): void {
  expect.soft(sink.hits, 'external sink').toEqual([])
  expect.soft(core.log.filter((line) => line.includes(tag)), 'core request log').toEqual([])
}
