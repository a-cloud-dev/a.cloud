import { Suspense } from 'react'
import { XIcon } from 'lucide-react'
import { AiPanel } from '@/features/ai/light'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { SidePane, useSidePane } from '@/ui/SidePane'
import { Skeleton } from '@/ui/Skeleton'
import { setAssistantOpen } from './assistantState'

function Body() {
  const t = useT()
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-11 shrink-0 items-center justify-between border-b border-border px-3">
        <span className="text-sm font-semibold">{t('shell.ai.title')}</span>
        <IconButton icon={XIcon} label={t('common.close')} small onClick={() => setAssistantOpen(false)} />
      </div>
      <Suspense fallback={<div className="p-3"><Skeleton rows={4} /></div>}>
        <AiPanel />
      </Suspense>
    </div>
  )
}

const PANEL = { default: 336, min: 280, max: 560 }

export function AssistantDock() {
  const t = useT()
  const pane = useSidePane(PANEL, true)
  return (
    <>
      {pane.anchor}
      {pane.known ? (
        <SidePane pane={pane} storageKey="assistant" label={t('shell.ai.title')} testId="assistant-panel" className="bg-sidebar" onClose={() => setAssistantOpen(false)}>
          <Body />
        </SidePane>
      ) : null}
    </>
  )
}
