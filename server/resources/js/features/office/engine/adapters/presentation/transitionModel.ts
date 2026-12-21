const DIRECTIONS = ['l', 'r', 'u', 'd'] as const
const DIAGONAL = ['lu', 'ru', 'ld', 'rd'] as const

export const EFFECTS = {
  none: { duration: 0, options: [''] },
  fade: { duration: 700, options: ['', 'smoothly', 'throughBlack'] },
  push: { duration: 1000, options: DIRECTIONS },
  wipe: { duration: 1000, options: [...DIRECTIONS, ...DIAGONAL] },
  cut: { duration: 0, options: ['', 'throughBlack'] },
} as const

export type Effect = keyof typeof EFFECTS
export type TransitionDraft = { kind: Effect | 'unsupported'; option: string; duration: string }

export function knownEffect(value: unknown): value is Effect {
  return typeof value === 'string' && Object.hasOwn(EFFECTS, value)
}

export function startEffect(kind: Effect): TransitionDraft {
  return { kind, option: EFFECTS[kind].options[0], duration: String(EFFECTS[kind].duration) }
}

export function readTransition(value: unknown): TransitionDraft {
  if (value === null) return startEffect('none')
  if (typeof value !== 'object' || value === null || !('kind' in value)) return { kind: 'unsupported', option: '', duration: '' }
  const { kind } = value
  const option = 'option' in value ? value.option : null
  const duration = 'durationMs' in value ? value.durationMs : null
  if (knownEffect(kind) && typeof option === 'string' && choices(kind).includes(option) && typeof duration === 'number' && Number.isInteger(duration) && duration >= 0 && duration <= 59000) {
    return { kind, option, duration: String(duration) }
  }
  return { kind: 'unsupported', option: '', duration: '' }
}

export function choices(kind: Effect): readonly string[] {
  return EFFECTS[kind].options
}

export function transitionParams(draft: TransitionDraft, index: number) {
  if (draft.kind === 'unsupported' || !choices(draft.kind).includes(draft.option) || !/^\d{1,5}$/.test(draft.duration)) return null
  const duration = Number(draft.duration)
  if (duration > 59000) return null
  return { index, kind: draft.kind, option: draft.option, duration }
}
