import { http } from '@inertiajs/react'
import type { CallJoin, CallStart } from '@/types/api'
import { readXsrfToken } from './xsrf'

const base = (plugin: string) => `/plugin-calls/${encodeURIComponent(plugin)}`

export async function joinCall(plugin: string, start: CallStart): Promise<CallJoin> {
  const response = await http.getClient().request({ method: 'post', url: base(plugin), data: start, headers: { Accept: 'application/json' } })
  const joined: CallJoin = JSON.parse(String(response.data))
  return joined
}

export function leaveCall(plugin: string, room: string): void {
  const token = readXsrfToken()
  void fetch(`${base(plugin)}/${encodeURIComponent(room)}`, { method: 'DELETE', keepalive: true, headers: token ? { 'X-XSRF-TOKEN': token } : {} }).catch(() => undefined)
}
