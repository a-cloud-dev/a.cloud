import type { ReactNode } from 'react'
import { useT } from '@/i18n'
import { InStrip } from '@/ui/navStrip'
import { ResizablePane } from '@/ui/ResizablePane'
import { SideCreate } from './CreateMenu'

const HIDDEN_BY_EDITOR = 'group-has-data-full-page-editor/body:hidden'

export function SideColumn({ strip, create, nav }: { strip: boolean; create: boolean; nav: ReactNode }) {
  const t = useT()
  if (strip) {
    return (
      <InStrip value>
        <aside aria-label={t('shell.side')} data-nav="strip" data-beside data-tw className={`scroll-thin flex w-17 shrink-0 flex-col gap-2 overflow-y-auto border-r border-border bg-sidebar px-1 py-2 ${HIDDEN_BY_EDITOR}`}>
          {create ? <SideCreate strip /> : null}
          {nav}
        </aside>
      </InStrip>
    )
  }
  return (
    <ResizablePane storageKey="sidenav" aria-label={t('shell.side')} side="left" defaultWidth={224} minWidth={180} maxWidth={380} data-tw data-nav="side" data-beside className={`border-r border-border bg-sidebar ${HIDDEN_BY_EDITOR}`}>
      <div className="scroll-thin flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-2 pb-4">
        {create ? <SideCreate /> : null}
        {nav}
      </div>
    </ResizablePane>
  )
}
