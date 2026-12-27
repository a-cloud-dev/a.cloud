import { readyView } from '@/ui/readyView'
import { onBundle } from './bundleArrival.ts'
import { useHeld } from './kept.ts'
import { prepareLateParts } from './lateParts.ts'

const beside = () => import('./beside.ts')

const navigation = readyView(() => beside().then((parts) => parts.PluginNavigation))
const windows = readyView(() => beside().then((parts) => parts.PluginWindows))
const host = readyView(() => beside().then((parts) => parts.WindowHost))

export const PluginNavigation = navigation.View
export const PluginWindows = windows.View

export const prepareApp = (): Promise<unknown> => {
  onBundle(() => void prepareLateParts().catch(() => undefined))
  return Promise.all([navigation.prepare(), windows.prepare(), host.prepare()])
}

export function WindowHost() {
  return useHeld().length > 0 ? <host.View /> : null
}
