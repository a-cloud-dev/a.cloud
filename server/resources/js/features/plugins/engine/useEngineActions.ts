import { useState } from 'react'
import { router } from '@inertiajs/react'
import { failureOf, type Failure } from './engine'

const ONLY = ['engine', 'store', 'pluginApps']

export type Payload = Record<string, string | number | boolean | null | { plugin: string; digest: string }[]>

export function useEngineActions() {
  const [failure, setFailure] = useState<Failure | null>(null)
  const [busy, setBusy] = useState(false)

  const run = (method: 'put' | 'post', url: string, data: Payload) => {
    setFailure(null)
    router[method](url, data, {
      preserveState: true,
      preserveScroll: true,
      only: ONLY,
      onStart: () => setBusy(true),
      onError: (errors) => setFailure(failureOf(errors)),
      onFinish: () => setBusy(false),
    })
  }

  return { run, busy, failure, dismiss: () => setFailure(null) }
}

export type EngineActions = ReturnType<typeof useEngineActions>

export function reviewSelection(select: string) {
  router.get('/admin/store', select === '' ? { tab: 'engine' } : { tab: 'engine', select }, { preserveState: true, preserveScroll: true, only: ['engine'] })
}
