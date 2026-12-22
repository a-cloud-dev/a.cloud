import type { Json } from '@a-cloud/ui/protocol'

export type Remembered = Record<string, Json>

export function readRemembered(key: string): Remembered {
  try {
    const value: Remembered | null = JSON.parse(sessionStorage.getItem(key) ?? 'null')
    return value ?? {}
  } catch (cause) {
    console.warn(`remembered state is unreadable: ${String(cause)}`)
    return {}
  }
}

export function writeRemembered(key: string, value: Remembered): void {
  try {
    sessionStorage.setItem(key, JSON.stringify(value))
  } catch (cause) {
    console.warn(`remembered state is not kept: ${String(cause)}`)
  }
}
