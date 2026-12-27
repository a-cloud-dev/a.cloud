import { getBytes } from '@/http/bytes'
import { startRealm, type Listener, type Realm } from '../realm/realm.ts'
import type { PluginRef } from './session.ts'

async function verified(plugin: PluginRef): Promise<Uint8Array> {
  const bytes = await getBytes(plugin.bundle)
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', new Uint8Array(bytes)))
  const hex = [...hash].map((byte) => byte.toString(16).padStart(2, '0')).join('')
  if (hex !== plugin.digest) throw new Error('the bundle is not the installed one')
  return bytes
}

export type Load = (plugin: PluginRef) => Promise<(listener: Listener) => Realm>

export const inSandbox: Load = (plugin) => verified(plugin).then((bytes) => (listener) => startRealm(bytes, listener))
