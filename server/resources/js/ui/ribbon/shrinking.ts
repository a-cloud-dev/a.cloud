import type { RibbonGroup } from '@a-cloud/ui/ribbon'

export type Level = 'full' | 'compact' | 'folded'

const hasGallery = (group: RibbonGroup): boolean => group.controls.some((control) => control.kind === 'gallery')

export function shrinkSteps(groups: readonly RibbonGroup[]): { id: string; to: Level }[] {
  const order = groups.map((group, at) => ({ group, at })).sort((one, other) => one.group.shrink - other.group.shrink || other.at - one.at)
  return [
    ...order.filter(({ group }) => hasGallery(group)).map(({ group }) => ({ id: group.id, to: 'compact' as const })),
    ...order.map(({ group }) => ({ id: group.id, to: 'folded' as const })),
  ]
}

export function levelsAfter(steps: readonly { id: string; to: Level }[], taken: number): ReadonlyMap<string, Level> {
  return new Map(steps.slice(0, taken).map(({ id, to }) => [id, to]))
}
