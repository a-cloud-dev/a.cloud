import { getBytes } from '@/http/bytes'
import { startRealm, type Listener, type Realm } from '../realm/realm.ts'
import { loadRichText } from './rich.tsx'
import type { PluginRef } from './session.ts'

async function verified(plugin: PluginRef): Promise<Uint8Array> {
  const bytes = await getBytes(plugin.bundle)
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', new Uint8Array(bytes)))
  const hex = [...hash].map((byte) => byte.toString(16).padStart(2, '0')).join('')
  if (hex !== plugin.digest) throw new Error('the bundle is not the installed one')
  return bytes
}

export type Load = (plugin: PluginRef) => Promise<(listener: Listener) => Realm>

async function preload(bytes: Uint8Array): Promise<void> {
  if (new TextDecoder().decode(bytes).includes('RichText')) await loadRichText()
}

export const inSandbox: Load = (plugin) => verified(plugin).then(async (bytes) => {
  await preload(bytes)
  return (listener) => startRealm(bytes, listener)
})
