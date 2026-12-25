import { createStore, useStore } from '../store'

export const NAV_SLOT = 'nav'
export const BAR_SLOT = 'bar'

const targets = createStore<ReadonlyMap<string, HTMLElement>>(new Map())

export function slotTarget(name: string): (element: HTMLElement | null) => void {
  return (element) => {
    const others = [...targets.get()].filter(([other]) => other !== name)
    targets.set(new Map(element ? [...others, [name, element]] : others))
  }
}

export function useSlot(name: string): HTMLElement | null {
  return useStore(targets).get(name) ?? null
}

let navCloser: (() => void) | null = null

export function setNavCloser(close: (() => void) | null): void {
  navCloser = close
}

export function closeNav(): void {
  navCloser?.()
}
