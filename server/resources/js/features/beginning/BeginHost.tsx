import { Suspense } from 'react'
import { usePage } from '@inertiajs/react'
import { useStore } from '@/store'
import { useWhileMounted } from '@/ui/hooks/useWhileMounted'
import { lazyView } from '@/ui/lazyView'
import { asked, begins } from './launch'

const BeginDialog = lazyView(() => import('./BeginDialog').then((module) => module.BeginDialog))

export function BeginHost() {
  const given = usePage().props.begins
  const question = useStore(asked)
  useWhileMounted(
    () => {
      begins.set(given)
      return () => undefined
    },
    undefined,
    JSON.stringify(given),
  )
  return question ? (
    <Suspense fallback={null}>
      <BeginDialog {...question} />
    </Suspense>
  ) : null
}
