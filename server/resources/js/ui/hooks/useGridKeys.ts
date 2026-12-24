import type { KeyboardEvent } from 'react'

export function useGridKeys(columns: number): (event: KeyboardEvent<HTMLElement>) => void {
  return (event) => {
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns, ArrowUp: -columns }[event.key]
    if (step === undefined) return
    const cells = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')]
    const next = cells[cells.findIndex((cell) => cell === event.target) + step]
    event.preventDefault()
    event.stopPropagation()
    next?.focus()
  }
}
