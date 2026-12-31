import { Suspense, lazy } from 'react'
import { usePage } from '@inertiajs/react'
import { loadTexts } from '@/i18n'
import { useAssistantOpen } from './assistantState'

const AssistantDock = lazy(() => Promise.all([import('./AssistantDock'), loadTexts(['assistant'])]).then(([m]) => ({ default: m.AssistantDock })))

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
