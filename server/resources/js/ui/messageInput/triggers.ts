import type { Trigger, TriggerItem } from './types'

export type ActiveTrigger = { trigger: Trigger; start: number; query: string }

const LONGEST_QUERY = 40
const SHOWN = 6

function startOf(before: string, char: string): number {
  const at = before.lastIndexOf(char)
  if (at < 0) return -1
  const lead = before.slice(0, at)
  const query = before.slice(at + char.length)
  if (/\S$/.test(lead) || /\s/.test(query) || query.length > LONGEST_QUERY) return -1
  return at
}

export function activeTrigger(triggers: readonly Trigger[], text: string, caret: number): ActiveTrigger | null {
  const before = text.slice(0, caret)
  let found: ActiveTrigger | null = null
  for (const trigger of triggers) {
    const start = startOf(before, trigger.char)
    if (start >= 0 && start >= (found?.start ?? 0)) found = { trigger, start, query: before.slice(start + trigger.char.length) }
  }
  return found
}

export function matchingItems({ trigger, query }: ActiveTrigger): TriggerItem[] {
  const needle = query.toLowerCase()
  return trigger.items.filter((item) => item.label.toLowerCase().includes(needle) || item.detail?.toLowerCase().includes(needle)).slice(0, SHOWN)
}

export function insertItem(text: string, { trigger, start }: ActiveTrigger, caret: number, item: TriggerItem): { text: string; caret: number } {
  const inserted = `${trigger.char}${item.label} `
  return { text: text.slice(0, start) + inserted + text.slice(caret), caret: start + inserted.length }
}
