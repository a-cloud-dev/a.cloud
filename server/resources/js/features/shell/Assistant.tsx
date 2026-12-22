import { Suspense, lazy } from 'react'
import { usePage } from '@inertiajs/react'
import { useAssistantOpen } from './assistantState'

const AssistantDock = lazy(() => import('./AssistantDock').then((m) => ({ default: m.AssistantDock })))

export function Assistant() {
  const { me, aiEnabled } = usePage().props
  const open = useAssistantOpen()
  if (!me || aiEnabled !== true || !open) return null
  return (
    <Suspense fallback={null}>
      <AssistantDock />
    </Suspense>
  )
}
