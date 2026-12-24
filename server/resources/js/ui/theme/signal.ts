export const SIGNALS = ['gray', 'amber', 'indigo', 'green', 'blue', 'red', 'violet', 'orange', 'teal', 'pink'] as const

export type Signal = (typeof SIGNALS)[number]

export type SignalColors = Record<Signal, string>

export const SIGNAL_LIGHT: SignalColors = {
  gray: '#8b8d93',
  amber: '#d4940f',
  indigo: '#5e6ad2',
  green: '#3d9a5b',
  blue: '#3b7bd4',
  red: '#d4544e',
  violet: '#8a5cc6',
  orange: '#dc7633',
  teal: '#2e9a92',
  pink: '#c65a8c',
}

export const SIGNAL_DARK: SignalColors = {
  gray: '#8e9097',
  amber: '#e5ac3a',
  indigo: '#8f98f0',
  green: '#5fbf7d',
  blue: '#6aa2ee',
  red: '#ec7a74',
  violet: '#ac86e2',
  orange: '#ef9558',
  teal: '#4fbdb4',
  pink: '#e07fad',
}

export const LABEL_SIGNALS: readonly Signal[] = ['blue', 'green', 'amber', 'violet', 'pink', 'teal', 'orange', 'red']

export const AVATAR_SIGNALS: readonly Signal[] = ['indigo', 'blue', 'teal', 'green', 'violet', 'pink', 'orange', 'red']

export function signalPath(signal: Signal): string {
  return `signal.${signal}`
}

export function signalOf(name: string, from: readonly Signal[]): Signal {
  let hash = 0
  for (const char of name) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0
  return from[hash % from.length] ?? 'gray'
}

export const SIGNAL_BG: Record<Signal, string> = {
  gray: 'bg-signal-gray',
  amber: 'bg-signal-amber',
  indigo: 'bg-signal-indigo',
  green: 'bg-signal-green',
  blue: 'bg-signal-blue',
  red: 'bg-signal-red',
  violet: 'bg-signal-violet',
  orange: 'bg-signal-orange',
  teal: 'bg-signal-teal',
  pink: 'bg-signal-pink',
}

export const SIGNAL_TEXT: Record<Signal, string> = {
  gray: 'text-signal-gray',
  amber: 'text-signal-amber',
  indigo: 'text-signal-indigo',
  green: 'text-signal-green',
  blue: 'text-signal-blue',
  red: 'text-signal-red',
  violet: 'text-signal-violet',
  orange: 'text-signal-orange',
  teal: 'text-signal-teal',
  pink: 'text-signal-pink',
}

export const AVATAR_SHADE = 0.22

export const AVATAR_BG: Record<Signal, string> = {
  gray: 'bg-[color-mix(in_srgb,var(--signal-gray),black_22%)] text-white dark:bg-signal-gray dark:text-background',
  amber: 'bg-[color-mix(in_srgb,var(--signal-amber),black_22%)] text-white dark:bg-signal-amber dark:text-background',
  indigo: 'bg-signal-indigo text-white dark:text-background',
  green: 'bg-[color-mix(in_srgb,var(--signal-green),black_22%)] text-white dark:bg-signal-green dark:text-background',
  blue: 'bg-[color-mix(in_srgb,var(--signal-blue),black_22%)] text-white dark:bg-signal-blue dark:text-background',
  red: 'bg-[color-mix(in_srgb,var(--signal-red),black_22%)] text-white dark:bg-signal-red dark:text-background',
  violet: 'bg-signal-violet text-white dark:text-background',
  orange: 'bg-[color-mix(in_srgb,var(--signal-orange),black_22%)] text-white dark:bg-signal-orange dark:text-background',
  teal: 'bg-[color-mix(in_srgb,var(--signal-teal),black_22%)] text-white dark:bg-signal-teal dark:text-background',
  pink: 'bg-[color-mix(in_srgb,var(--signal-pink),black_22%)] text-white dark:bg-signal-pink dark:text-background',
}

export const SIGNAL_TINT: Record<Signal, string> = {
  gray: 'bg-signal-gray/22',
  amber: 'bg-signal-amber/22',
  indigo: 'bg-signal-indigo/22',
  green: 'bg-signal-green/22',
  blue: 'bg-signal-blue/22',
  red: 'bg-signal-red/22',
  violet: 'bg-signal-violet/22',
  orange: 'bg-signal-orange/22',
  teal: 'bg-signal-teal/22',
  pink: 'bg-signal-pink/22',
}
