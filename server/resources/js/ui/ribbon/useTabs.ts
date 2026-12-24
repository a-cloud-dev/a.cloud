import { useState, useSyncExternalStore } from 'react'
import type { RibbonTab } from '@a-cloud/ui/ribbon'
import type { Values } from './values'

export function useTabs(all: readonly RibbonTab[], values: Values, told: (id: string) => void) {
  const shown = useSyncExternalStore(values.subscribe, values.shown, values.shown)
  const asked = useSyncExternalStore(values.subscribe, values.tab, values.tab)
  const [picked, pick] = useState<{ chosen?: string; ordinary?: string; over?: string }>({})
  const tabs = all.filter((tab) => !tab.context || shown.includes(tab.id))
  if (asked !== picked.over) pick({ chosen: asked ?? picked.chosen, ordinary: asked ?? picked.ordinary, over: asked })
  const active = tabs.find((tab) => tab.id === picked.chosen) ?? tabs.find((tab) => tab.id === picked.ordinary) ?? tabs[0]
  const choose = (id: string) => {
    const context = all.find((tab) => tab.id === id)?.context
    pick({ ...picked, chosen: id, ordinary: context ? (picked.ordinary ?? active?.id) : id })
    told(id)
  }
  return { tabs, active, choose }
}
