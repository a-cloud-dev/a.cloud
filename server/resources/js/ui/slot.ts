import { createStore, useStore } from '@/store'

export const NAV_SLOT = 'nav'
export const BAR_SLOT = 'bar'
export const TOP_SLOT = 'top'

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

export const timesNavClosed = createStore(0)

export const closeNav = (): void => timesNavClosed.set(timesNavClosed.get() + 1)
