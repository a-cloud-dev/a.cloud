import { useSyncExternalStore } from 'react'
import { useT } from '@/i18n'
import type { Session } from './session.ts'

export function useWindowNote({ plugin: { name }, subscribe, begun }: Session, window: number): { note: string; isBegun: boolean } {
  const t = useT()
  const from = useSyncExternalStore(subscribe, () => begun.from(window))
  if (!from) return { note: t('plugin.from', { name }), isBegun: false }
  return { note: t('begin.line', { app: name, from: t('begin.from', { name: from.name }) }), isBegun: true }
}
