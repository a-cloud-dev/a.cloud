import { createContext, use, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { Head, router } from '@inertiajs/react'
import { PlusIcon, XIcon } from 'lucide-react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { AppHeader } from '@/ui/AppHeader'
import { ColumnBar } from '@/ui/ListColumn'
import { cn } from '@/ui/cn'
import { Avatar } from '@/ui/Avatar'
import { IconButton, IconLink } from '@/ui/Button'
import { useAppBar, useAppFilled, useAppNav, useAppPrimary, useAppSettings } from '@/ui/hooks/appBar'
import { useBackCloses } from '@/ui/hooks/useBackCloses'
import { useAtFirstDraw, useUnasked } from '@/ui/hooks/useUnasked'
import { NAV_SLOT, useSlot } from '@/ui/hooks/slot'
import { TABLET_QUERY, useMediaQuery } from '@/ui/hooks/useMediaQuery'
import { NavItem } from '@/ui/NavItem'
import { NavSection } from '@/ui/kit/NavSection'
import { TabLinks } from '@/ui/kit/TabLinks'
import { Page } from '@/ui/Page'
import { Tabs } from '@/ui/Tabs'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { ResizablePane } from '@/ui/ResizablePane'
import { Sheet, SheetContent, SheetTitle } from '@/ui/shadcn/sheet'
import type { Session } from './session.ts'
import { Filled, NamedByFrame } from './named.ts'
import { useNavTold } from './navTold.ts'
import { InStrip } from '@/ui/navStrip'
import { sectionButtons } from './planning.tsx'
import { useCopy } from './useCopy.ts'
import { ColumnFrame, ColumnWayBack, useColumnWayBack } from './listColumn.tsx'

type Of<K extends TreeNode['type']> = Extract<TreeNode, { type: K }>
type Shell<K extends TreeNode['type']> = { session: Session; node: Of<K>; children?: ReactNode }

const OpenedWith = createContext<ReadonlyArray<number | string>>([])
const PANEL = { default: 400, min: 320, max: 720 }
const SQUARE_SIZE = { header: 20, nav: 16 }
const OUT_OF_FLOW: ReadonlySet<TreeNode['type'] | undefined> = new Set(['AppHeader', 'SidePanel', 'ListColumn', 'NavSection', 'NavItem', 'NavAction', 'Dialog', 'Hotkey', 'FilePicker', 'CommandPicker', 'Ribbon'])
const FRAMED: ReadonlyArray<TreeNode['type'] | undefined> = ['AppHeader', 'SidePanel', 'ListColumn', 'Ribbon']

export function PageFrame({ session, node, parts }: { session: Session; node: Of<'Page'>; parts: ReadonlyArray<{ type: TreeNode['type'] | undefined; element: ReactNode }> }) {
  const settings = node.props.settings === undefined ? null : session.link(node.props.settings)
  useAppSettings(settings === null ? null : () => router.visit(settings))
  const of = (type: TreeNode['type']) => parts.filter((part) => part.type === type).map((part) => part.element)
  const header = of('AppHeader')
  const panels = of('SidePanel')
  const openedWith = useAtFirstDraw(node.children)
  const listed = node.children.map((child) => (typeof child === 'number' ? session.node(child) : undefined)).find((child) => child?.type === 'ListColumn')
  const column = listed?.type === 'ListColumn' ? listed : undefined
  const back = useColumnWayBack(session, column)
  const headed = header.length === 0 ? null : <ColumnWayBack value={back}>{header}</ColumnWayBack>
  const rest = parts.filter((part) => !FRAMED.includes(part.type)).map((part) => part.element)
  const ribbon = of('Ribbon')
  const inFlow = node.children.filter((child, index): child is number => typeof child === 'number' && !OUT_OF_FLOW.has(parts[index]?.type))
  const sole = header.length === 0 && inFlow.length === 1 ? session.node(inFlow[0] ?? 0) : undefined
  const fill = node.props.fill === true || (sole?.type === 'Surface' && sole.props.height === 'fill')
  useAppFilled(fill)
  useAppNav(useNavTold(session, node.id))
  const filled = (
    <Filled value>
      <div data-slot="page" data-fill className="flex h-full min-h-0 flex-col text-foreground">
        {headed ?? (back ? <ColumnBar back={back} title={node.props.title} /> : null)}
        <div data-slot="page-body" className="scroll-thin flex min-h-0 min-w-0 flex-1 flex-col overflow-auto [&>*]:shrink-0">
          {rest}
        </div>
      </div>
    </Filled>
  )
  const body = (
    <div data-slot="page-body" className={cn('flex min-w-0 flex-col gap-4 [&>button]:self-start', node.props.width === 'readable' && 'mx-auto w-full max-w-3xl')}>
      {rest}
    </div>
  )
  return (
    <>
      <Head title={node.props.tabTitle ?? node.props.title} />
      <OpenedWith value={openedWith}>
      <div className="flex h-full min-h-0">
        <ColumnFrame node={column} column={of('ListColumn')}>
          {ribbon.length === 0 ? null : <div className="shrink-0 max-md:order-last">{ribbon}</div>}
          <div className="min-h-0 min-w-0 flex-1">
          {fill ? filled : header.length === 0 ? (
            <Page title={node.props.title} leading={back} actions={<From name={session.plugin.name} />}>
              {node.props.lead ? <p className={cn('mb-4 text-sm text-muted-foreground', node.props.width === 'readable' && 'mx-auto max-w-3xl')}>{node.props.lead}</p> : null}
              {body}
            </Page>
          ) : (
            <div data-slot="page" className="flex h-full min-h-0 flex-col text-foreground">
              {headed}
              <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-4 py-4 md:px-6">{body}</div>
            </div>
          )}
          </div>
        </ColumnFrame>
        {panels}
      </div>
      </OpenedWith>
    </>
  )
}

export function From({ name }: { name: string }) {
  const t = useT()
  if (use(NamedByFrame)) return null
  return <span className="hidden text-xs text-subtle sm:inline">{t('plugin.from', { name })}</span>
}

export function HeaderPart({ session, node, children }: Shell<'AppHeader'> & { children: ReactNode[] }) {
  const { title, colour } = node.props
  const back = use(ColumnWayBack)
  const square = colour ? <Avatar name={title} color={colour} square size={SQUARE_SIZE.header} /> : null
  const at = node.children.findIndex((child) => typeof child === 'number' && session.node(child)?.type === 'Spacer')
  const from = <From name={session.plugin.name} />
  return (
    <AppHeader
      title={title}
      sticky
      leading={back || square ? <>{back}{square}</> : undefined}
      wrap={at >= 0}
      actions={at >= 0 ? children.slice(at + 1) : from}
    >
      {at >= 0 ? from : null}
      {at >= 0 ? children.slice(0, at) : children}
    </AppHeader>
  )
}

export function TabsPart({ session, node }: Shell<'Tabs'>) {
  const { label, items, active } = node.props
  const links = items.flatMap((item) => {
    const href = item.to === undefined ? null : session.link(item.to)
    return href === null ? [] : [{ id: item.id, label: item.label, href }]
  })
  if (links.length === items.length) return <TabLinks label={label} tabs={links} active={active ?? null} />
  return <Tabs label={label} value={active ?? ''} tabs={items} divided={false} onChange={(id) => void session.emit(node.id, 'change', id)} />
}

export function NavSectionPart({ session, node, children }: Shell<'NavSection'>) {
  const target = useSlot(NAV_SLOT)
  const { strip } = useAppBar()
  const { title, action } = node.props
  const add = action !== undefined && node.events.includes('action') ? <IconButton small icon={PlusIcon} label={action} onClick={() => void session.emit(node.id, 'action', null)} /> : undefined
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

export function NavItemPart({ session, node }: Shell<'NavItem'>) {
  const { label, to, icon, colour, active } = node.props
  const href = session.link(to)
  if (href === null) return null
  const leading = colour ? <Avatar name={label} color={colour} square size={SQUARE_SIZE.nav} /> : PLUGIN_ICON_GLYPHS[icon ?? 'list']
  return <NavItem href={href} label={label} icon={leading} active={active ?? false} count={node.props.count} strong={node.props.strong} prefetch={false} />
}

export function NavActionPart({ session, node }: Shell<'NavAction'>) {
  const listens = node.events.includes('press')
  useAppPrimary(listens ? { label: node.props.label, icon: PLUGIN_ICON_GLYPHS[node.props.icon ?? 'plus'], run: () => void session.emit(node.id, 'press', null) } : null)
  return null
}

export function IconButtonPart({ session, node }: Shell<'IconButton'>) {
  const { icon, label, pressed, disabled, to, copy } = node.props
  const copyGiven = useCopy(session)
  const listens = node.events.includes('press')
  const press = () => {
    if (copy !== undefined) void copyGiven(copy)
    if (listens) session.emit(node.id, 'press', null)
  }
  const href = to === undefined ? null : session.link(to)
  if (href !== null) return <IconLink href={href} icon={PLUGIN_ICON_GLYPHS[icon]} label={label} count={node.props.count} />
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

export function SidePanelPart({ session, node, children }: Shell<'SidePanel'>) {
  const t = useT()
  const narrow = useMediaQuery(TABLET_QUERY)
  const { label } = node.props
  const close = node.events.includes('close') ? () => void session.emit(node.id, 'close', null) : undefined
  const openedWith = use(OpenedWith)
  const unasked = useUnasked(narrow && openedWith.includes(node.id) && node.props.linked !== true && close !== undefined, () => close?.())
  useBackCloses(narrow && !unasked && close !== undefined, () => close?.())
  if (unasked) return null
  const content = (
    <>
      <header className="flex h-toolbar shrink-0 items-center gap-2 border-b border-border pr-2 pl-4">
        <h2 title={label} className="min-w-0 flex-1 truncate text-base font-semibold">{label}</h2>
        <span className="shrink-0 text-xs text-subtle">{t('plugin.from', { name: session.plugin.name })}</span>
        {sectionButtons(session, node.id, node.props.actions, node.events)}
        {close ? <IconButton icon={XIcon} label={t('common.close')} onClick={close} /> : null}
      </header>
      <div className="scroll-thin flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 [&>*]:shrink-0 [&>button]:self-start">{children}</div>
    </>
  )
  if (narrow) {
    return (
      <Sheet open onOpenChange={(open) => (open ? undefined : close?.())}>
        <SheetContent side="right" aria-describedby={undefined} className="w-full max-w-full bg-background sm:w-md">
          <SheetTitle className="sr-only">{label}</SheetTitle>
          {content}
        </SheetContent>
      </Sheet>
    )
  }
  return (
    <ResizablePane
      storageKey={`plugin-panel:${session.plugin.id}`}
      side="right"
      defaultWidth={PANEL.default}
      minWidth={PANEL.min}
      maxWidth={PANEL.max}
      aria-label={label}
      className="min-h-0 border-l border-border bg-background"
      onKeyDown={(event) => {
        if (event.key === 'Escape' && !event.defaultPrevented) close?.()
      }}
    >
      {content}
    </ResizablePane>
  )
}
