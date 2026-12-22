import { Suspense } from 'react'
import { XIcon } from 'lucide-react'
import { AiPanel } from '@/features/ai/light'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { Drawer } from '@/ui/Drawer'
import { ResizablePane } from '@/ui/ResizablePane'
import { Skeleton } from '@/ui/Skeleton'
import { useIsTablet } from '@/ui/hooks/useMediaQuery'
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

export function AssistantDock() {
  const t = useT()
  const tablet = useIsTablet()
  if (tablet) {
    return (
      <Drawer open side="right" title={t('shell.ai.title')} className="p-0 pb-0" onOpenChange={(open) => !open && setAssistantOpen(false)}>
        <Body />
      </Drawer>
    )
  }
  return (
    <ResizablePane
      storageKey="assistant"
      side="right"
      defaultWidth={336}
      minWidth={280}
      maxWidth={560}
      aria-label={t('shell.ai.title')}
      data-testid="assistant-panel"
      className="border-l border-border bg-sidebar"
    >
      <Body />
    </ResizablePane>
  )
}
