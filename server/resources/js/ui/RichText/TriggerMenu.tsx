import { useSyncExternalStore } from 'react'
import { glyph, type LucideIcon } from '../Icon'
import { Option } from '../kit/Option'
import { Popover } from '../Popover'
import type { Trigger, TriggerStore } from './plugins/trigger'

export type Choice = { id: string; label: string; description?: string; icon?: LucideIcon; group?: string; take: (trigger: Trigger) => void }

type Props = { store: TriggerStore; label: string; choices: readonly Choice[]; emptyText?: string }

export const useTrigger = (store: TriggerStore) => useSyncExternalStore(store.subscribe, store.get, store.get)

export function TriggerMenu({ store, label, choices, emptyText }: Props) {
  const { trigger, active } = useTrigger(store)
  const marked = Math.min(active, choices.length - 1)
  const pick = (index: number) => {
    if (trigger) choices[index]?.take(trigger)
  }
  store.offer({ count: choices.length, pick })
  return (
    <Popover focus="keep" open={trigger !== null && (choices.length > 0 || emptyText !== undefined)} onOpenChange={() => store.dismiss()} target={trigger?.rect ?? null} role="listbox" size="menu" padding="list" label={label}>
      {choices.length === 0 ? <p className="px-2 py-2 text-sm text-muted-foreground">{emptyText}</p> : null}
      {choices.map((choice, index) => (
        <div key={choice.id}>
          {choice.group && choice.group !== choices[index - 1]?.group ? <p className="px-2 pt-2 pb-0.5 text-xs text-subtle">{choice.group}</p> : null}
          <Option selected={index === marked} active={index === marked} onHover={() => store.setActive(index)} onPick={() => pick(index)}>
            {choice.icon ? <span className="inline-flex shrink-0 text-muted-foreground">{glyph(choice.icon, 16)}</span> : null}
            <span className="min-w-0 flex-1">
              <span className="block truncate">{choice.label}</span>
              {choice.description ? <span className="block truncate text-xs text-muted-foreground">{choice.description}</span> : null}
            </span>
          </Option>
        </div>
      ))}
    </Popover>
  )
}
