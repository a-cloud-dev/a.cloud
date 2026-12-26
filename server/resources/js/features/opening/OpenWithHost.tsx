import { Suspense } from 'react'
import { useStore } from '@/ui/store'
import { lazyView } from '@/ui/lazyView'
import { openWith } from './launch'

const OpenWithDialog = lazyView(() => import('./OpenWithDialog').then((module) => module.OpenWithDialog))

export function OpenWithHost() {
  const asked = useStore(openWith)
  return asked ? (
    <Suspense fallback={null}>
      <OpenWithDialog entry={asked.entry} />
    </Suspense>
  ) : null
}
