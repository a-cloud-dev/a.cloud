import { use } from 'react'
import { MoreVerticalIcon, XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { cn } from '@/ui/cn'
import { useBackCloses } from '@/ui/hooks/useBackCloses'
import { LINES_TOUCH } from '@/ui/lineField'
import { Menu } from '@/ui/Menu'
import { SidePane, useSidePane } from '@/ui/SidePane'
import { chooseItem, menuEntries } from './actions.tsx'
import { isHome } from './home.ts'
import { sends, type PartProps } from './part.ts'
import { sectionButtons } from './planning.tsx'
import { OpenedWith, PanelInPlace } from './shell.tsx'
import { useCopy } from './useCopy.ts'
import { useUnasked } from './useUnasked.ts'

const PANEL = { default: 400, min: 320, max: 720 }

export function SidePanelPart({ session, node, children }: PartProps<'SidePanel'>) {
  const close = sends(session, node)('close')
  const pane = useSidePane(PANEL, close !== undefined)
  return (
    <>
      {pane.anchor}
      {pane.known ? (
        <ShownPanel session={session} node={node} pane={pane} close={close}>
          {children}
        </ShownPanel>
      ) : null}
    </>
  )
}

type Shown = PartProps<'SidePanel'> & { pane: ReturnType<typeof useSidePane>; close: (() => void) | undefined }

const LEADING_LINE = 'has-[[data-slot=stack]>[data-line]:first-child]:pt-1'

function PanelMenu({ session, node }: PartProps<'SidePanel'>) {
  const t = useT()
  const copy = useCopy(session)
  const { menu = [] } = node.props
  if (menu.length === 0) return null
  return <Menu align="end" trigger={<IconButton icon={MoreVerticalIcon} label={t('plugin.panel.more')} tip={false} />} entries={menuEntries({ items: menu }, chooseItem(session, node.id, node.events, copy))} />
}

function ShownPanel({ session, node, pane, close, children }: Shown) {
  const t = useT()
  const { label } = node.props
  const openedWith = use(OpenedWith)
  const unasked = useUnasked(pane.covering && openedWith.includes(node.id) && node.props.linked !== true && close !== undefined, () => close?.())
  useBackCloses(use(PanelInPlace) && pane.covering && !unasked && close !== undefined, () => close?.())
  if (unasked) return null
  return (
    <SidePane pane={pane} storageKey={`plugin-panel:${session.plugin.id}`} label={label} onClose={close} takesFocus={!openedWith.includes(node.id)}>
      <header className="flex h-toolbar shrink-0 items-center gap-2 border-b border-border pr-2 pl-4">
        <h2 title={label} className="min-w-0 flex-1 truncate text-base font-semibold">{label}</h2>
        {isHome(session.plugin) ? null : <span className="shrink-0 text-xs text-subtle">{t('plugin.from', { name: session.plugin.name })}</span>}
        {sectionButtons(session, node.id, node.props.actions, node.events)}
        <PanelMenu session={session} node={node} />
        {close ? <IconButton icon={XIcon} label={t('common.close')} onClick={close} /> : null}
      </header>
      <div className={cn('scroll-thin flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4', LEADING_LINE, ' [&>*]:shrink-0 [&>button]:self-start', LINES_TOUCH)}>{children}</div>
    </SidePane>
  )
}
