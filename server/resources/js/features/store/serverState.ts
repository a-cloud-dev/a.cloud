import type { AdminServerView } from '@/types/api'

export function addressOf(id: string): string {
  return `/admin/plugins/${encodeURIComponent(id)}/component-servers`
}

export function nameOf(server: AdminServerView): string {
  return server.port === 443 ? server.host : `${server.host}:${server.port}`
}

export function problemOf(server: AdminServerView) {
  if (server.reach === 'never') return 'never'
  if (server.reach === 'unresolved') return 'unresolved'
  return server.reach === 'own-network' && !server.inNetwork ? 'refused' : null
}

export function isEntered(entries: readonly AdminServerView[], host: string, port: string): boolean {
  return entries.some((entry) => entry.host === host.trim() && entry.port === Number(port))
}
