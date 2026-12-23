import { lazy, Suspense, useSyncExternalStore, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { Properties, Property } from '@/ui/kit/Properties'
import { Item } from '@/ui/List'
import { ProgressBar } from '@/ui/ProgressBar'
import { Section } from '@/ui/Section'
import { Row, Spacer, Stack } from '@/ui/Stack'
import { Text } from '@/ui/Text'
import { RemoteDialog } from './RemoteDialog.tsx'
import { footed } from './footed.tsx'
import { RemoteEmpty, RemoteMenu, RemoteSwitch, RemoteToast, rowActions } from './actions.tsx'
import { BoardPart } from './board.tsx'
import { RemoteCommandPicker } from './commands.tsx'
import { RemoteTitleField, RemoteTree } from './documents.tsx'
import { RemoteList } from './lists.tsx'
import { RemoteNameField } from './names.tsx'
import { RemoteColourField, sectionButtons } from './planning.tsx'
import { RemoteTable } from './tables.tsx'
import { RemoteButton } from './buttons.tsx'
import { RemoteSearchField, RemoteToggleChip } from './toolbar.tsx'
import { InProperty } from './property.ts'
import { RemoteExtra } from './extras.tsx'
import { linkOf } from './linkOf.ts'
import { CopyButton } from './copy.tsx'
import { RemoteFilePicker } from './files.tsx'
import { RemoteDateField, RemoteTimeField, RemoteMultiSelect, RemoteSelect } from './choices.tsx'
import { RemoteCheckbox, RemoteTextField } from './fields.tsx'
import { DateMark } from './dates.tsx'
import { AvatarMark, IconMark, MarkView, Marks } from './marks.tsx'
import { HeaderPart, IconButtonPart, NavActionPart, NavItemPart, NavSectionPart, PageFrame, SidePanelPart, TabsPart } from './shell.tsx'
import { fileAddress, type Session } from './session.ts'
import { RemoteBanner } from './covers.tsx'
import { RichTextPart } from './rich.tsx'
import { RemoteCrumbs } from './crumbs.tsx'
import { RemoteDiff } from './diff.tsx'
import { RemoteSurface } from './surface.tsx'
import { RemoteCall } from './call/RemoteCall.tsx'

const RemoteChart = lazy(() => import('./chart.tsx'))
const RemoteTimeline = lazy(() => import('./timeline.tsx'))
const RemoteGraph = lazy(() => import('./graph.tsx'))
const RemoteMailBody = lazy(() => import('./mail.tsx').then((module) => ({ default: module.RemoteMailBody })))

export function RemoteNode({ session, id }: { session: Session; id: number }): ReactNode {
  const t = useT()
  const node = useSyncExternalStore(session.subscribe, () => session.node(id))
  const files = useSyncExternalStore(session.subscribe, session.pageFiles)
  if (!node) return null
  const listens = (name: string) => node.events.includes(name)
  const press = (name: string) => (listens(name) ? () => void session.emit(id, name, null) : undefined)
  const from = t('plugin.from', { name: session.plugin.name })
  const children = node.children.map((child) => (typeof child === 'string' ? child : <RemoteNode key={child} session={session} id={child} />))

  switch (node.type) {
    case 'Page':
      return (
        <PageFrame
          session={session}
          node={node}
          parts={node.children.map((child, index) => ({ type: typeof child === 'string' ? undefined : session.node(child)?.type, element: children[index] }))}
        />
      )
    case 'AppHeader':
      return (
        <HeaderPart session={session} node={node}>
          {children}
        </HeaderPart>
      )
    case 'Tabs':
      return <TabsPart session={session} node={node} />
    case 'NavSection':
      return (
        <NavSectionPart session={session} node={node}>
          {children}
        </NavSectionPart>
      )
    case 'NavItem':
      return <NavItemPart session={session} node={node} />
    case 'NavAction':
      return <NavActionPart session={session} node={node} />
    case 'SidePanel':
      return (
        <SidePanelPart session={session} node={node}>
          {children}
        </SidePanelPart>
      )
    case 'IconButton':
      return <IconButtonPart session={session} node={node} />
    case 'Section':
      return (
        <Section title={node.props.title} hint={node.props.hint} facts={node.props.facts ? <Marks session={session} marks={node.props.facts} links /> : undefined} actions={sectionButtons(session, id, node.props.actions, node.events)}>
          {children}
        </Section>
      )
    case 'List':
      return (
        <RemoteList session={session} id={id} props={node.props} events={node.events} rows={node.children} draw={(row) => (typeof row === 'string' ? row : <RemoteNode key={row} session={session} id={row} />)} />
      )
    case 'ListItem': {
      const source = fileAddress(files, node.props.file)
      const href = source ?? linkOf(session, node.props.to) ?? undefined
      const onPress = press('press')
      const pressable = href !== undefined || onPress !== undefined
      const marks = node.props.trailing ? <Marks session={session} marks={node.props.trailing} links /> : undefined
      const actions = rowActions({ session, id, label: t('plugin.row.actions', { title: node.props.title }), actions: node.props.actions ?? [], events: node.events })
      return (
        <Item
          itemKey={node.props.id}
          name={node.props.title}
          title={node.props.struck ? <Text struck>{node.props.title}</Text> : node.props.title}
          description={node.props.description}
          meta={node.props.meta}
          leading={node.props.leading ? <Marks session={session} marks={node.props.leading} links={!pressable} /> : undefined}
          trailing={
            marks || actions.kept || node.props.copy ? (
              <>
                {marks ? <span data-ends className="contents">{marks}</span> : null}
                {node.props.copy ? <CopyButton text={node.props.copy} /> : null}
                {actions.kept}
              </>
            ) : undefined
          }
          actions={actions.revealed}
          folded={actions.folded}
          selected={node.props.selected}
          href={href}
          download={source !== undefined}
          onClick={onPress}
        />
      )
    }
    case 'Stack':
      return (
        <Stack gap={node.props.gap} columns={node.props.columns} aside={node.props.aside && children.length > 1 ? children.at(-1) : undefined}>
          {node.props.aside && children.length > 1 ? children.slice(0, -1) : children}
        </Stack>
      )
    case 'Row':
      return (
        <Row gap={node.props.gap} align={node.props.align} wrap={node.props.wrap}>
          {children}
        </Row>
      )
    case 'Text':
      return (
        <Text tone={node.props.tone} size={node.props.size} struck={node.props.struck}>
          {children}
        </Text>
      )
    case 'DateText':
      return <DateMark {...node.props} />
    case 'Icon':
      return <IconMark {...node.props} />
    case 'Avatar':
      return <AvatarMark session={session} {...node.props} />
    case 'StatusChip':
      return <MarkView session={session} mark={{ kind: 'chip', ...node.props }} links />
    case 'Tag':
      return <MarkView session={session} mark={{ kind: 'tag', ...node.props }} links />
    case 'ProgressBar':
      return <ProgressBar value={node.props.value} label={node.props.label} />
    case 'TextField':
      return <RemoteTextField session={session} id={id} props={node.props} events={node.events} />
    case 'Select':
      return <RemoteSelect session={session} id={id} props={node.props} events={node.events} />
    case 'MultiSelectField':
      return <RemoteMultiSelect session={session} id={id} props={node.props} events={node.events} />
    case 'TimeField':
      return <RemoteTimeField session={session} id={id} props={node.props} events={node.events} />
    case 'DateField':
      return <RemoteDateField session={session} id={id} props={node.props} events={node.events} />
    case 'Properties':
      return <Properties label={node.props.label}>{children}</Properties>
    case 'Property':
      return (
        <Property label={node.props.label} href={linkOf(session, node.props.to)} after={node.props.copy ? <CopyButton text={node.props.copy} /> : undefined}>
          <InProperty value>{children}</InProperty>
        </Property>
      )
    case 'SearchField':
      return <RemoteSearchField session={session} id={id} props={node.props} events={node.events} />
    case 'ToggleChip':
      return <RemoteToggleChip session={session} id={id} props={node.props} events={node.events} />
    case 'Spacer':
      return <Spacer />
    case 'Checkbox':
      return <RemoteCheckbox session={session} id={id} props={node.props} events={node.events} />
    case 'Button':
      return (
        <RemoteButton session={session} props={node.props} press={press('press')}>
          {children}
        </RemoteButton>
      )
    case 'Form':
      return (
        <form
          aria-label={node.props.label}
          className="flex w-full max-w-xl flex-col items-start gap-3"
          onSubmit={(event) => {
            event.preventDefault()
            if (session.uploads.count() === 0) press('submit')?.()
          }}
          onKeyDown={(event) => {
            if (event.key !== 'Enter' || !(event.metaKey || event.ctrlKey) || event.defaultPrevented) return
            event.preventDefault()
            event.currentTarget.requestSubmit()
          }}
        >
          {node.props.error ? <Callout tone="danger">{node.props.error}</Callout> : null}
          {footed(session, node.children, children)}
        </form>
      )
    case 'Dialog':
      return (
        <RemoteDialog session={session} from={from} props={node.props} close={press('close')}>
          {footed(session, node.children, children)}
        </RemoteDialog>
      )
    case 'FilePicker':
      return <RemoteFilePicker session={session} id={id} from={from} props={node.props} events={node.events} />
    case 'Menu':
      return <RemoteMenu session={session} id={id} props={node.props} events={node.events} />
    case 'Switch':
      return <RemoteSwitch session={session} id={id} props={node.props} events={node.events} />
    case 'Empty':
      return <RemoteEmpty props={node.props}>{children}</RemoteEmpty>
    case 'Toast':
      return <RemoteToast session={session} id={id} props={node.props} events={node.events} />
    case 'CommandPicker':
      return <RemoteCommandPicker session={session} id={id} from={from} props={node.props} events={node.events} />
    case 'RichText':
      return (
        <RichTextPart session={session} id={id} props={node.props} events={node.events} />
      )
    case 'Board':
      return <BoardPart session={session} node={node} />
    case 'Table':
      return <RemoteTable session={session} id={id} props={node.props} events={node.events} />
    case 'TitleField':
      return <RemoteTitleField session={session} id={id} props={node.props} events={node.events} />
    case 'Tree':
      return <RemoteTree session={session} id={id} props={node.props} events={node.events} />
    case 'Banner':
      return <RemoteBanner session={session} id={id} props={node.props} events={node.events} src={fileAddress(files, node.props.file)} />
    case 'Crumbs':
      return <RemoteCrumbs session={session} props={node.props} />
    case 'Diff':
      return <RemoteDiff props={node.props} />
    case 'Callout':
      return (
        <Callout tone={node.props.tone} title={node.props.title}>
          {children}
        </Callout>
      )
    case 'Chart':
      return (
        <Suspense fallback={<div className="h-60 w-full" />}>
          <RemoteChart props={node.props} onPress={listens('press') ? (chosen) => void session.emit(id, 'press', chosen) : undefined} />
        </Suspense>
      )
    case 'ColourField':
      return <RemoteColourField session={session} id={id} props={node.props} events={node.events} />
    case 'Graph':
      return (
        <Suspense fallback={<div className="h-80 w-full" />}>
          <RemoteGraph session={session} id={id} props={node.props} events={node.events} />
        </Suspense>
      )
    case 'Timeline':
      return (
        <Suspense fallback={<div className="h-60 w-full" />}>
          <RemoteTimeline session={session} id={id} props={node.props} events={node.events} />
        </Suspense>
      )
    case 'MailBody':
      return (
        <Suspense fallback={<div className="h-40 w-full" />}>
          <RemoteMailBody plugin={session.plugin.id} message={node.props.message} />
        </Suspense>
      )
    case 'CallRoom':
      return <RemoteCall session={session} id={id} props={node.props} listens={listens} />
    case 'NameField':
      return <RemoteNameField session={session} id={id} props={node.props} events={node.events} />
    case 'Surface':
      return <RemoteSurface session={session} id={id} props={node.props} />
    case 'FileField':
    case 'Image':
    case 'FileLink':
    case 'WhenVisible':
    case 'Hotkey':
    case 'Popover':
    case 'DropArea':
      return (
        <RemoteExtra session={session} id={id} node={node}>
          {children}
        </RemoteExtra>
      )
  }
}
