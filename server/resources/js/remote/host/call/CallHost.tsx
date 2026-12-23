import { lazy, Suspense } from 'react'
import { useRunningCall } from './store'

const CallView = lazy(() => import('./CallView.tsx'))

export function CallHost() {
  const call = useRunningCall()
  return call ? (
    <Suspense fallback={null}>
      <CallView key={`${call.plugin}\n${call.room}`} call={call} />
    </Suspense>
  ) : null
}
