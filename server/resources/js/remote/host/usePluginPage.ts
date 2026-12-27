import { useEffect, useEffectEvent } from 'react'
import { router } from '@inertiajs/react'
import { follow, type Watching } from '@/http/changes'
import { liveRooms } from '@/http/liveRooms'
import { every, later } from '@/ui/timers'
import type { PluginRef } from './session.ts'

type PluginPage = { plugin: PluginRef; files?: Record<string, string>; watching?: Watching | null }

const LINKS_LAST_MS = 30 * 60_000

const loadAgain = (only: readonly string[] | null) =>
  new Promise<void>((resolve) => {
    router.reload({ only: only?.map((name) => `data.${name}`) ?? ['data'], preserveErrors: true, onFinish: () => resolve() })
  })

const renewLinks = () => router.reload({ only: ['files'], preserveErrors: true })

export function usePluginPage({ plugin, files, watching }: PluginPage): void {
  const room = watching?.key
  const address = useEffectEvent(() => watching)
  useEffect(() => (room === undefined ? undefined : follow(() => address(), loadAgain, later, liveRooms)), [room])

  const edition = [plugin.digest, plugin.assets ?? '', ...(plugin.development ? [plugin.development] : [])].join('.')
  useEffect(
    () =>
      router.on('before', (event) => {
        event.detail.visit.headers['X-Plugin-Edition'] = edition
      }),
    [edition],
  )

  useEffect(() => (files && Object.keys(files).length > 0 ? every(renewLinks, LINKS_LAST_MS) : undefined), [files])
}
