import type { Signal } from './signal'

export const ENTRY_GROUND: Record<Signal, string> = {
  gray: 'bg-[color-mix(in_srgb,var(--signal-gray),black_20%)] dark:bg-signal-gray',
  amber: 'bg-signal-amber',
  indigo: 'bg-signal-indigo',
  green: 'bg-[color-mix(in_srgb,var(--signal-green),black_20%)] dark:bg-signal-green',
  blue: 'bg-[color-mix(in_srgb,var(--signal-blue),black_10%)] dark:bg-signal-blue',
  red: 'bg-[color-mix(in_srgb,var(--signal-red),black_10%)] dark:bg-signal-red',
  violet: 'bg-signal-violet',
  orange: 'bg-[color-mix(in_srgb,var(--signal-orange),black_20%)] dark:bg-signal-orange',
  teal: 'bg-[color-mix(in_srgb,var(--signal-teal),black_20%)] dark:bg-signal-teal',
  pink: 'bg-[color-mix(in_srgb,var(--signal-pink),black_10%)] dark:bg-signal-pink',
}

export const ENTRY_STROKE: Record<Signal, string> = {
  gray: 'stroke-[color-mix(in_srgb,var(--signal-gray),black_20%)] dark:stroke-signal-gray',
  amber: 'stroke-signal-amber',
  indigo: 'stroke-signal-indigo',
  green: 'stroke-[color-mix(in_srgb,var(--signal-green),black_20%)] dark:stroke-signal-green',
  blue: 'stroke-[color-mix(in_srgb,var(--signal-blue),black_10%)] dark:stroke-signal-blue',
  red: 'stroke-[color-mix(in_srgb,var(--signal-red),black_10%)] dark:stroke-signal-red',
  violet: 'stroke-signal-violet',
  orange: 'stroke-[color-mix(in_srgb,var(--signal-orange),black_20%)] dark:stroke-signal-orange',
  teal: 'stroke-[color-mix(in_srgb,var(--signal-teal),black_20%)] dark:stroke-signal-teal',
  pink: 'stroke-[color-mix(in_srgb,var(--signal-pink),black_10%)] dark:stroke-signal-pink',
}

export const ENTRY_FILL: Record<Signal, string> = {
  gray: `${ENTRY_GROUND.gray} text-white dark:text-background`,
  amber: `${ENTRY_GROUND.amber} text-foreground dark:text-background`,
  indigo: `${ENTRY_GROUND.indigo} text-white dark:text-background`,
  green: `${ENTRY_GROUND.green} text-white dark:text-background`,
  blue: `${ENTRY_GROUND.blue} text-white dark:text-background`,
  red: `${ENTRY_GROUND.red} text-white dark:text-background`,
  violet: `${ENTRY_GROUND.violet} text-white dark:text-background`,
  orange: `${ENTRY_GROUND.orange} text-white dark:text-background`,
  teal: `${ENTRY_GROUND.teal} text-white dark:text-background`,
  pink: `${ENTRY_GROUND.pink} text-white dark:text-background`,
}

export const ENTRY_PAST: Record<Signal, string> = {
  gray: 'bg-[color-mix(in_srgb,var(--signal-gray),var(--background)_70%)] text-foreground',
  amber: 'bg-[color-mix(in_srgb,var(--signal-amber),var(--background)_70%)] text-foreground',
  indigo: 'bg-[color-mix(in_srgb,var(--signal-indigo),var(--background)_70%)] text-foreground',
  green: 'bg-[color-mix(in_srgb,var(--signal-green),var(--background)_70%)] text-foreground',
  blue: 'bg-[color-mix(in_srgb,var(--signal-blue),var(--background)_70%)] text-foreground',
  red: 'bg-[color-mix(in_srgb,var(--signal-red),var(--background)_70%)] text-foreground',
  violet: 'bg-[color-mix(in_srgb,var(--signal-violet),var(--background)_70%)] text-foreground',
  orange: 'bg-[color-mix(in_srgb,var(--signal-orange),var(--background)_70%)] text-foreground',
  teal: 'bg-[color-mix(in_srgb,var(--signal-teal),var(--background)_70%)] text-foreground',
  pink: 'bg-[color-mix(in_srgb,var(--signal-pink),var(--background)_70%)] text-foreground',
}

export const ENTRY_LINE: Record<Signal, string> = {
  gray: 'border border-signal-gray bg-background text-foreground',
  amber: 'border border-signal-amber bg-background text-foreground',
  indigo: 'border border-signal-indigo bg-background text-foreground',
  green: 'border border-signal-green bg-background text-foreground',
  blue: 'border border-signal-blue bg-background text-foreground',
  red: 'border border-signal-red bg-background text-foreground',
  violet: 'border border-signal-violet bg-background text-foreground',
  orange: 'border border-signal-orange bg-background text-foreground',
  teal: 'border border-signal-teal bg-background text-foreground',
  pink: 'border border-signal-pink bg-background text-foreground',
}

export const ENTRY_HATCH: Record<Signal, string> = {
  gray: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-gray),transparent_75%)_0_4px,transparent_4px_9px)]',
  amber: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-amber),transparent_75%)_0_4px,transparent_4px_9px)]',
  indigo: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-indigo),transparent_75%)_0_4px,transparent_4px_9px)]',
  green: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-green),transparent_75%)_0_4px,transparent_4px_9px)]',
  blue: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-blue),transparent_75%)_0_4px,transparent_4px_9px)]',
  red: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-red),transparent_75%)_0_4px,transparent_4px_9px)]',
  violet: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-violet),transparent_75%)_0_4px,transparent_4px_9px)]',
  orange: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-orange),transparent_75%)_0_4px,transparent_4px_9px)]',
  teal: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-teal),transparent_75%)_0_4px,transparent_4px_9px)]',
  pink: 'bg-[repeating-linear-gradient(135deg,color-mix(in_srgb,var(--signal-pink),transparent_75%)_0_4px,transparent_4px_9px)]',
}

export const TICK_LINE: Record<Signal, string> = {
  gray: 'border-[color-mix(in_srgb,var(--signal-gray),black_20%)] dark:border-signal-gray',
  amber: 'border-[color-mix(in_srgb,var(--signal-amber),black_20%)] dark:border-signal-amber',
  indigo: 'border-[color-mix(in_srgb,var(--signal-indigo),black_20%)] dark:border-signal-indigo',
  green: 'border-[color-mix(in_srgb,var(--signal-green),black_20%)] dark:border-signal-green',
  blue: 'border-[color-mix(in_srgb,var(--signal-blue),black_20%)] dark:border-signal-blue',
  red: 'border-[color-mix(in_srgb,var(--signal-red),black_20%)] dark:border-signal-red',
  violet: 'border-[color-mix(in_srgb,var(--signal-violet),black_20%)] dark:border-signal-violet',
  orange: 'border-[color-mix(in_srgb,var(--signal-orange),black_20%)] dark:border-signal-orange',
  teal: 'border-[color-mix(in_srgb,var(--signal-teal),black_20%)] dark:border-signal-teal',
  pink: 'border-[color-mix(in_srgb,var(--signal-pink),black_20%)] dark:border-signal-pink',
}
