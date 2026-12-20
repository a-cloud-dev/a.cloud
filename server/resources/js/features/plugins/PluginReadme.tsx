import { useState } from 'react'
import { useT } from '@/i18n'
import { Markdown } from '@/ui/Markdown'
import { Skeleton } from '@/ui/Skeleton'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'
import type { PluginCatalogItemView } from '@/types/api'
import { storeApi } from './storeApi'

type State = { status: 'loading' | 'failed'; text?: never } | { status: 'ready'; text: string }

export function PluginReadme({ item }: { item: PluginCatalogItemView }) {
  const t = useT()
  const [state, setState] = useState<State>({ status: 'loading' })
  const { id, readmeUrl } = item
  useLoadOnChange(readmeUrl ?? id, () => {
    const controller = new AbortController()
    const result = readmeUrl ? storeApi.fetchReadme(readmeUrl, controller.signal) : storeApi.catalogReadme(id, controller.signal)
    void result.then(
      (text) => { if (!controller.signal.aborted) setState({ status: 'ready', text }) },
      () => { if (!controller.signal.aborted) setState({ status: 'failed' }) },
    )
    return () => controller.abort()
  })
  if (state.status === 'ready') return <Markdown text={state.text} />
  if (state.status === 'failed') return <p className="text-muted-foreground">{t('admin.store.preview.readmeFailed')}</p>
  return (
    <div className="flex flex-col gap-2" aria-label={t('admin.store.preview.loading')}>
      <Skeleton className="h-5 w-1/3" />
      <Skeleton className="h-4 w-full" />
      <Skeleton className="h-4 w-5/6" />
    </div>
  )
}
