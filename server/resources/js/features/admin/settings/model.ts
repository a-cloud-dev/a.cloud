import type { InstanceSettingsView, UpdateInstanceSettings } from '@/types/api'

export type Draft = UpdateInstanceSettings

export function draftOf(settings: InstanceSettingsView): Draft {
  return {
    name: settings.name,
    language: settings.language,
    startPage: settings.startPage,
    linksEnabled: settings.linksEnabled,
    linkExpiryDays: settings.linkExpiryDays,
    linkPasswordRequired: settings.linkPasswordRequired,
  }
}

export function isDirty(draft: Draft, saved: InstanceSettingsView): boolean {
  return JSON.stringify(draft) !== JSON.stringify(draftOf(saved))
}

export function expiryOf(text: string): number {
  const days = Number.parseInt(text, 10)
  return Number.isFinite(days) ? Math.min(Math.max(days, 0), 3650) : 0
}
