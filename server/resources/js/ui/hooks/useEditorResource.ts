import { useEffect, useEffectEvent, useState } from 'react'

type Disposable = { dispose: () => void }
type Load<T> = { kind: 'loading' } | { kind: 'failed'; message: string } | { kind: 'ready'; value: T }

export function useEditorResource<T extends Disposable>(key: string, open: (signal: AbortSignal) => Promise<T>): Load<T> {
  const [record, setRecord] = useState<{ key: string; load: Load<T> } | null>(null)
  const load = useEffectEvent(open)
  useEffect(() => {
    const controller = new AbortController()
    let current: T | null = null
    void load(controller.signal).then((value) => {
      if (controller.signal.aborted) {
        value.dispose()
        return
      }
      current = value
      setRecord({ key, load: { kind: 'ready', value } })
    }, (cause: unknown) => {
      if (!controller.signal.aborted) setRecord({ key, load: { kind: 'failed', message: cause instanceof Error ? cause.message : 'Cannot open editor' } })
    })
    return () => {
      controller.abort()
      current?.dispose()
    }
  }, [key])
  return record?.key === key ? record.load : { kind: 'loading' }
}
