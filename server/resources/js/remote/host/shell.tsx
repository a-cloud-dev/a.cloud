import { createContext, use, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { Head, router } from '@inertiajs/react'
import { PlusIcon, XIcon } from 'lucide-react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { cn } from '@/ui/cn'
import { Avatar } from '@/ui/Avatar'
import { IconButton, IconLink } from '@/ui/Button'
import { targetOf } from '@/ui/dom/outside'
import { linkOf } from './linkOf.ts'
import { useAppBar, useBarPart, useAppNav, useAppPrimary, useAppSettings } from '@/ui/appBar'
import { PageHeading } from '@/ui/PageHeading'
import { PageGuard } from './leaving.tsx'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { useBackCloses } from '@/ui/hooks/useBackCloses'
import { useCreated } from '@/ui/hooks/useCreated'
import { useUnasked } from '@/remote/host/useUnasked'
import { NAV_SLOT, useSlot } from '@/ui/slot'
import { NavItem } from '@/ui/NavItem'
import { NavSection } from '@/ui/kit/NavSection'
import { TabLinks } from '@/ui/kit/TabLinks'
import { Page, PageWidth } from '@/ui/Page'
import { Tabs } from '@/ui/Tabs'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { SidePane, useSidePane } from '@/ui/SidePane'
import { sends, type NodeOf, type PartProps } from './part.ts'
import type { Session } from './session.ts'
import { Filled, OwnHeading } from './named.ts'
import { useNavTold } from './navTold.ts'
import { InStrip } from '@/ui/navStrip'
import { sectionButtons } from './planning.tsx'
import { useCopy } from './useCopy.ts'
import { ColumnFrame, useWayBack } from './listColumn.tsx'
import { useInPlace } from './inPlace.ts'
import { PageActions } from './pageActions.ts'
import { From } from './header.tsx'
import { PageSearch } from './pageSearch.tsx'
import { LINES_TOUCH } from '@/ui/lineField'
import { ROUND_ACTION_ROOM } from '@/ui/RoundAction'

const OpenedWith = createContext<ReadonlyArray<number | string>>([])
const PanelInPlace = createContext(true)
const PANEL = { default: 400, min: 320, max: 720 }
const SQUARE_SIZE = 16
const OUT_OF_FLOW: ReadonlySet<TreeNode['type'] | undefined> = new Set(['AppHeader', 'SidePanel', 'ListColumn', 'NavSection', 'NavItem', 'NavAction', 'Dialog', 'Hotkey', 'FilePicker', 'CommandPicker', 'Ribbon', 'FileBar', 'Toast'])
const SCROLLS_ITSELF: ReadonlySet<TreeNode['type'] | undefined> = new Set(['Surface', 'Calendar'])
const FRAMED: ReadonlyArray<TreeNode['type'] | undefined> = ['AppHeader', 'SidePanel', 'ListColumn', 'Ribbon', 'FileBar']

export function PageFrame({ session, node, parts: all }: { session: Session; node: NodeOf<'Page'>; parts: ReadonlyArray<{ type: TreeNode['type'] | undefined; element: ReactNode }> }) {
  const parts = all.filter((part) => part.type !== 'NavSection')
  const settings = node.props.settings === undefined ? null : session.link(node.props.settings)
  useAppSettings(sends(session, node)('settings') ?? (settings === null ? null : () => router.visit(settings)))
  const of = (type: TreeNode['type']) => parts.filter((part) => part.type === type).map((part) => part.element)
  const header = of('AppHeader')
  const panels = of('SidePanel')
  const openedWith = useCreated(() => node.children)
  const listed = node.children.map((child) => (typeof child === 'number' ? session.node(child) : undefined)).find((child) => child?.type === 'ListColumn')
  const column = listed?.type === 'ListColumn' ? listed : undefined
  const phone = useIsPhone()
  const isOwn = node.props.heading === 'content'
  const isReadable = node.props.width === 'readable'
  const isListed = phone && column !== undefined && column.props.open !== true
  const headed = node.children.map((child) => (typeof child === 'number' ? session.node(child) : undefined)).find((child) => child?.type === 'AppHeader')
  const headNode = headed?.type === 'AppHeader' ? headed : undefined
  const back = useWayBack(session, column, headNode)
  const panelInPlace = useInPlace(session, panels.length > 0)
  const rest = parts.filter((part) => !FRAMED.includes(part.type)).map((part) => part.element)
  const ribbon = of('Ribbon')
  const fileBar = of('FileBar')
  const inFlow = node.children.filter((child, index): child is number => typeof child === 'number' && !OUT_OF_FLOW.has(all[index]?.type))
  const sole = inFlow.length === 1 ? session.node(inFlow[0] ?? 0) : undefined
  const fill = node.props.fill === true || fileBar.length > 0 || (header.length === 0 && sole?.type === 'Surface' && sole.props.height === 'fill')
  useBarPart('filled', fill)
  useAppNav(useNavTold(session, node.id), (id) => void session.emit(id, 'press', null))
  const tab = node.props.tabTitle ?? node.props.title
  if (session.state().standing) return parts.map((part) => part.element)
  const filled = (
    <Filled value>
      <div data-slot="page" data-fill className="flex h-full min-h-0 flex-col text-foreground">
        <Head title={tab} />
        {header.length > 0 ? header : fileBar.length > 0 || isOwn ? null : <PageHeading title={node.props.title} />}
        <div data-slot="page-body" className={cn('scroll-thin flex min-h-0 min-w-0 flex-1 flex-col overflow-auto [&>*]:shrink-0', !SCROLLS_ITSELF.has(sole?.type) && ROUND_ACTION_ROOM)}>
          {rest}
        </div>
      </div>
    </Filled>
  )
  const body = (
    <div data-slot="page-body" className={cn('flex min-w-0 flex-col gap-4 [&>button]:self-start', LINES_TOUCH)}>
      {rest}
    </div>
  )
  return (
    <>
      <PageGuard session={session} unsaved={node.props.unsaved} />
      {isListed || fileBar.length > 0 ? null : <PageActions session={session} header={headNode} fill={fill} title={fill && (header.length > 0 || back) ? (headNode?.props.title ?? node.props.title) : undefined} back={back} />}
      <OwnHeading value={isOwn}>
        <OpenedWith value={openedWith}>
        <div className="flex h-full min-h-0">
          <ColumnFrame node={column} column={of('ListColumn')}>
            {ribbon.length === 0 ? null : <div className="shrink-0 max-md:order-last">{ribbon}</div>}
            <div className="min-h-0 min-w-0 flex-1">
            {fill ? filled : header.length === 0 ? (
              <Page readable={isReadable} title={isOwn ? undefined : node.props.title} tab={tab} actions={<From name={session.plugin.name} />}>
                {node.props.lead ? <p className="mb-4 text-sm text-muted-foreground">{node.props.lead}</p> : null}
                {body}
              </Page>
            ) : (
              <div data-slot="page" className="flex h-full min-h-0 flex-col text-foreground">
                <Head title={tab} />
                <div className={cn('scroll-thin min-h-0 flex-1 overflow-y-auto px-4 py-4 md:px-6', ROUND_ACTION_ROOM)}>
                  <PageWidth readable={isReadable}>
                    {header}
                    {body}
                  </PageWidth>
                </div>
              </div>
            )}
            </div>
          </ColumnFrame>
          <PanelInPlace value={panelInPlace}>{panels}</PanelInPlace>
          {fileBar.length > 0 ? fileBar : <PageSearch session={session} node={node} />}
        </div>
        </OpenedWith>
      </OwnHeading>
    </>
  )
}

export function TabsPart({ session, node }: PartProps<'Tabs'>) {
  const { label, items, active } = node.props
  const links = items.flatMap((item) => {
    const href = item.to === undefined ? null : session.link(item.to)
    return href === null ? [] : [{ id: item.id, label: item.label, href }]
  })
  if (links.length === items.length) return <TabLinks label={label} tabs={links} active={active ?? null} />
  return <Tabs label={label} value={active ?? ''} tabs={items} divided={false} onChange={(id) => void session.emit(node.id, 'change', id)} />
}

export function NavSectionPart({ session, node, children }: PartProps<'NavSection'>) {
  const target = useSlot(NAV_SLOT)
  const { strip } = useAppBar()
  const { title, action } = node.props
  const act = sends(session, node)('action')
  const add = action !== undefined && act ? <IconButton small icon={PlusIcon} label={action} onClick={act} /> : undefined
  return target === null
    ? null
    : createPortal(
        <InStrip value={strip}>
          <NavSection title={title} action={add}>
            {children}
          </NavSection>
        </InStrip>,
        target,
      )
}

export function NavItemPart({ session, node }: PartProps<'NavItem'>) {
  const { label, to, icon, colour, active, pressed } = node.props
  const href = linkOf(session, to) ?? undefined
  const press = sends(session, node)('press')
  if (href === undefined && !press) return null
  const leading = colour ? <Avatar name={label} color={colour} square size={SQUARE_SIZE} /> : PLUGIN_ICON_GLYPHS[icon ?? 'list']
  return <NavItem href={href} onPress={press} pressed={pressed} label={label} icon={leading} active={active ?? false} count={node.props.count} strong={node.props.strong} prefetch={false} />
}

export function NavActionPart({ session, node }: PartProps<'NavAction'>) {
  const run = sends(session, node)('press')
  useAppPrimary(run ? { label: node.props.label, icon: PLUGIN_ICON_GLYPHS[node.props.icon ?? 'plus'], run } : null)
  return null
}

export function IconButtonPart({ session, node }: PartProps<'IconButton'>) {
  const { icon, label, pressed, disabled, to, copy } = node.props
  const copyGiven = useCopy(session)
  const listens = node.events.includes('press')
  const press = () => {
    if (copy !== undefined) void copyGiven(copy)
    if (listens) session.emit(node.id, 'press', null)
  }
  const href = linkOf(session, to)
  if (href !== null) return <IconLink href={href} target={targetOf(href)} icon={PLUGIN_ICON_GLYPHS[icon]} label={label} count={node.props.count} />
  return (
    <IconButton
      small
      icon={PLUGIN_ICON_GLYPHS[icon]}
      label={label}
      count={node.props.count}
      filled={pressed}
      aria-pressed={pressed}
      disabled={disabled}
      onClick={copy !== undefined || listens ? press : undefined}
    />
  )
}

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

function ShownPanel({ session, node, pane, close, children }: Shown) {
  const t = useT()
  const { label } = node.props
  const openedWith = use(OpenedWith)
  const unasked = useUnasked(pane.covering && openedWith.includes(node.id) && node.props.linked !== true && close !== undefined, () => close?.())
  useBackCloses(use(PanelInPlace) && pane.covering && !unasked && close !== undefined, () => close?.())
  if (unasked) return null
  return (
    <SidePane pane={pane} storageKey={`plugin-panel:${session.plugin.id}`} label={label} onClose={close}>
      <header className="flex h-toolbar shrink-0 items-center gap-2 border-b border-border pr-2 pl-4">
        <h2 title={label} className="min-w-0 flex-1 truncate text-base font-semibold">{label}</h2>
        <span className="shrink-0 text-xs text-subtle">{t('plugin.from', { name: session.plugin.name })}</span>
        {sectionButtons(session, node.id, node.props.actions, node.events)}
        {close ? <IconButton icon={XIcon} label={t('common.close')} onClick={close} /> : null}
      </header>
      <div className={cn('scroll-thin flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 [&>*]:shrink-0 [&>button]:self-start', LINES_TOUCH)}>{children}</div>
    </SidePane>
  )
}
