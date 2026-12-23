import type { RibbonItem } from '@a-cloud/ui/ribbon'
import type { MenuEntry } from '../Menu'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'

type Pick = { chosen: string | undefined; off: readonly string[]; pick: (id: string) => void; preview?: (id: string | null) => void }

export function grouped<T extends { group?: string }>(items: readonly T[]): { group: string | undefined; items: T[] }[] {
  return items.reduce<{ group: string | undefined; items: T[] }[]>((groups, item) => {
    const last = groups.at(-1)
    if (last && last.group === item.group) return [...groups.slice(0, -1), { group: last.group, items: [...last.items, item] }]
    return [...groups, { group: item.group, items: [item] }]
  }, [])
}

export function menuEntries(items: readonly RibbonItem[], { chosen, off, pick, preview }: Pick): MenuEntry[] {
  const ticking = chosen !== undefined
  return grouped(items).flatMap(({ group, items: members }, index): MenuEntry[] => [
    ...(group === undefined ? [] : [{ kind: 'heading' as const, id: `heading:${index}`, label: group }]),
    ...members.flatMap((item): MenuEntry[] => [
      ...(item.separator ? [{ kind: 'separator' as const, id: `line:${item.id}` }] : []),
      {
        id: item.id,
        label: item.label,
        icon: item.icon === undefined ? undefined : PLUGIN_ICON_GLYPHS[item.icon],
        shortcut: item.shortcut,
        disabled: off.includes(item.id),
        checked: ticking ? item.id === chosen : undefined,
        onHighlight: (on) => preview?.(on ? item.id : null),
        onSelect: () => pick(item.id),
      },
    ]),
  ])
}
