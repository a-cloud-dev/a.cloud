import type { MessageKey } from '@/i18n'
import type { ChipTone } from '@/ui/kit'
import type { ManagerAbility, ManagerKeyState, ManagerKeyView } from '@/types/api'

export const ABILITIES = {
  'apps:read': { label: 'admin.managers.ability.read', hint: 'admin.managers.ability.readHint' },
  'apps:write': { label: 'admin.managers.ability.write', hint: 'admin.managers.ability.writeHint' },
  'apps:approve': { label: 'admin.managers.ability.approve', hint: 'admin.managers.ability.approveHint' },
  'sources:write': { label: 'admin.managers.ability.sources', hint: 'admin.managers.ability.sourcesHint' },
  'pools:write': { label: 'admin.managers.ability.pools', hint: 'admin.managers.ability.poolsHint' },
} as const satisfies Record<ManagerAbility, { label: MessageKey; hint: MessageKey }>

const WARNINGS = [
  ['apps:approve', 'admin.managers.ability.approveWarning'],
  ['sources:write', 'admin.managers.ability.sourcesWarning'],
] as const satisfies readonly (readonly [ManagerAbility, MessageKey])[]

export const warningsOf = (chosen: readonly ManagerAbility[]): MessageKey[] => WARNINGS.filter(([ability]) => chosen.includes(ability)).map(([, warning]) => warning)

export type OfferedAbility = keyof typeof ABILITIES

const OF_THE_INSTANCE: readonly OfferedAbility[] = ['sources:write', 'pools:write']

export const isOffered = (ability: string): ability is OfferedAbility => Object.hasOwn(ABILITIES, ability)

export const offeredAbilities = (isForAllApps: boolean): OfferedAbility[] => Object.keys(ABILITIES).filter(isOffered).filter((ability) => isForAllApps || !OF_THE_INSTANCE.includes(ability))

export const STATES: Readonly<Record<ManagerKeyState, { label: MessageKey; tone: ChipTone }>> = {
  valid: { label: 'admin.managers.state.valid', tone: 'success' },
  expired: { label: 'admin.managers.state.expired', tone: 'warning' },
  revoked: { label: 'admin.managers.state.revoked', tone: 'neutral' },
  makerLeft: { label: 'admin.managers.state.makerLeft', tone: 'warning' },
  restored: { label: 'admin.managers.state.restored', tone: 'warning' },
}

export const isEnded = (key: ManagerKeyView): boolean => key.state !== 'valid'

export const listOf = (text: string): string[] =>
  text
    .split(/[\s,]+/)
    .map((one) => one.trim())
    .filter(Boolean)
