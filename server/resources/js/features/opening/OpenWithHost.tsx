import { Suspense } from 'react'
import { useRequest } from '@/ui/hooks/request'
import { lazyView } from '@/ui/lazyView'
import { openWith } from './launch'

const OpenWithDialog = lazyView(() => import('./OpenWithDialog').then((module) => module.OpenWithDialog))

export function OpenWithHost() {
  const asked = useRequest(openWith)
  return asked ? (
    <Suspense fallback={null}>
      <OpenWithDialog entry={asked.entry} />
    </Suspense>
  ) : null
}
