import { router } from '@inertiajs/react'
import { useEffect } from 'react'
import { later } from './timers'
import { readStored, useStoredValue, writeStored } from './hooks/useStoredValue'

export type RecentItem = { href: string; title: string }

const KEY = 'acloud.recent'
const LIMIT = 8
const SETTLE_MS = 400
const SKIPPED = /^\/(home|login|logout|account|admin|setup)(\/|$)/

function parse(text: string | null): RecentItem[] {
  try {
    const value: unknown = JSON.parse(text ?? '[]')
    return Array.isArray(value) ? value.filter((item): item is RecentItem => typeof item?.href === 'string' && typeof item?.title === 'string') : []
  } catch {
    return []
  }
}

function remember(href: string, title: string): void {
  const path = new URL(href, 'http://local').pathname
  if (SKIPPED.test(path) || path.split('/').filter(Boolean).length < 2 || title.trim() === '') return
  try {
    const rest = parse(readStored(KEY)).filter((item) => item.href !== href)
    writeStored(KEY, JSON.stringify([{ href, title }, ...rest].slice(0, LIMIT)))
  } catch {
    return
  }
}

export function useRecordRecent(): void {
  useEffect(
    () =>
      router.on('navigate', (event) => {
        const href = event.detail.page.url
        later(() => remember(href, document.title), SETTLE_MS)
      }),
    [],
  )
}

export function useRecent(): RecentItem[] {
  const text = useStoredValue(KEY, '[]')
  return parse(text)
}
