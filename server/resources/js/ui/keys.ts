import type { KeyboardEvent } from 'react'

type Step = -1 | 0 | 1

const VERTICAL: Record<string, Step> = { ArrowUp: -1, ArrowDown: 1 }
const SIDEWAYS: Record<string, Step> = { ArrowLeft: -1, ArrowRight: 1 }

export const vertical = (key: string): Step => VERTICAL[key] ?? 0

export const sideways = (key: string): Step => SIDEWAYS[key] ?? 0

export const around = (index: number, count: number): number => (index + count) % count

export function amongAll<T>(items: readonly T[], at: number, key: string): T | undefined {
  if (at < 0) return undefined
  if (key === 'Home') return items[0]
  if (key === 'End') return items.at(-1)
  const step = sideways(key)
  return step === 0 ? undefined : items[around(at + step, items.length)]
}

export function gridKeys(columns: number): (event: KeyboardEvent<HTMLElement>) => void {
  return (event) => {
    const step = sideways(event.key) + vertical(event.key) * columns
    if (step === 0) return
    const cells = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')]
    event.preventDefault()
    event.stopPropagation()
    cells[cells.findIndex((cell) => cell === event.target) + step]?.focus()
  }
}
