import { Suspense, useSyncExternalStore, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { Properties, Property } from '@/ui/kit/Properties'
import { ProgressBar } from '@/ui/ProgressBar'
import { formClass, Row, Spacer, Stack } from '@/ui/Stack'
import { Text } from '@/ui/Text'
import { RemoteDialog } from './RemoteDialog.tsx'
import { RemoteDockWindow } from './dock.tsx'
import { RibbonPart } from './ribbon.tsx'
import { FileBarPart } from './fileBar.tsx'
import { footed } from './footed.tsx'
import { RemoteEmpty, RemoteMenu, RemoteSwitch, RemoteToast } from './actions.tsx'
import { BoardPart } from './board.tsx'
import { RemoteCommandPicker } from './commands.tsx'
import { RemoteTitleField, RemoteTree } from './documents.tsx'
import { RemoteList } from './lists.tsx'
import { RemoteNameField } from './names.tsx'
import { RemotePeopleField } from './people.tsx'
import { RemoteColourField, sectionButtons } from './planning.tsx'
import { RemoteTable } from './tables.tsx'
import { isOutside } from '@/ui/OutsideLink'
import { RemoteButton } from './buttons.tsx'
import { RemoteSearchField, RemoteToggleChip } from './toolbar.tsx'
import { InProperty } from './property.ts'
import { RemoteExtra } from './extras.tsx'
import { linkOf } from './linkOf.ts'
import { CopyButton } from './copy.tsx'
import { RemoteListItem } from './listItem.tsx'
import { RemoteFilePicker } from './files.tsx'
import { RemoteDateField, RemoteTimeField, RemoteMultiSelect, RemoteSelect } from './choices.tsx'
import { RemoteCheckbox, RemoteTextField } from './fields.tsx'
import { DateMark } from './dates.tsx'
import { AvatarMark, IconMark, MarkView, Marks } from './marks.tsx'
import { HeaderPart } from './header.tsx'
import { ColumnSection, ListColumnPart } from './listColumn.tsx'
import { IconButtonPart, NavActionPart, NavItemPart, NavSectionPart, PageFrame, SidePanelPart, TabsPart } from './shell.tsx'
import { fileAddress, type Session } from './session.ts'
import { RemoteBanner } from './covers.tsx'
import { RichTextPart } from './rich.tsx'
import { RemoteCrumbs } from './crumbs.tsx'
import { RemoteDiff } from './diff.tsx'
import { RemoteSurface } from './surface.tsx'
import { RemoteCall } from './call/RemoteCall.tsx'
import { RemoteDrawing } from './drawings.tsx'
import { PartBoundary } from './PartBoundary.tsx'
import { RemoteFileActions } from './fileActions.tsx'
import { RemoteMailBody } from './lazyParts.ts'
import { RemoteNotice } from './notice.tsx'

export function RemoteNode({ session, id }: { session: Session; id: number }): ReactNode {
  const node = useSyncExternalStore(session.subscribe, () => session.node(id))
  return (
    <PartBoundary of={node} retry={session.retry}>
      <DrawnNode session={session} id={id} />
    </PartBoundary>
  )
}

function DrawnNode({ session, id }: { session: Session; id: number }): ReactNode {
  const t = useT()
  const node = useSyncExternalStore(session.subscribe, () => session.node(id))
  const files = useSyncExternalStore(session.subscribe, session.pageFiles)
  if (!node) return null
  const listens = (name: string) => node.events.includes(name)
  const press = (name: string) => (listens(name) ? () => void session.emit(id, name, null) : undefined)
  const from = t('plugin.from', { name: session.plugin.name })
  const children = node.children.map((child) => (typeof child === 'string' ? child : <RemoteNode key={child} session={session} id={child} />))

  switch (node.type) {
    case 'FileActions':
      return <RemoteFileActions session={session} props={node.props} />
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
          {node.children.map((child, index) => (typeof child === 'string' ? child : <RemoteNode key={`${index}:${session.node(child)?.type}`} session={session} id={child} />))}
        </NavSectionPart>
      )
    case 'NavItem':
      return <NavItemPart session={session} node={node} />
    case 'NavAction':
      return <NavActionPart session={session} node={node} />
    case 'ListColumn':
      return (
        <ListColumnPart session={session} node={node}>
          {children}
        </ListColumnPart>
      )
    case 'SidePanel':
      return (
        <SidePanelPart session={session} node={node}>
          {children}
        </SidePanelPart>
      )
    case 'Ribbon':
      return <RibbonPart session={session} node={node} />
    case 'FileBar':
      return <FileBarPart session={session} node={node} />
    case 'Windows':
    case 'RibbonState':
    case 'FileBarState':
      return null
    case 'DockWindow':
      return (
        <RemoteDockWindow session={session} node={node}>
          {children}
        </RemoteDockWindow>
      )
    case 'IconButton':
      return <IconButtonPart session={session} node={node} />
    case 'Section':
      return (
        <ColumnSection title={node.props.title} hint={node.props.hint} facts={node.props.facts ? <Marks session={session} marks={node.props.facts} links wrap /> : undefined} actions={sectionButtons(session, id, node.props.actions, node.events)}>
          {children}
        </ColumnSection>
      )
    case 'List':
      return (
        <RemoteList session={session} id={id} props={node.props} events={node.events} rows={node.children} draw={(row) => (typeof row === 'string' ? row : <RemoteNode key={row} session={session} id={row} />)} />
      )
    case 'ListItem':
      return <RemoteListItem session={session} id={id} node={node} files={files} below={children} />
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
      return <MarkView session={session} mark={{ kind: 'chip', ...node.props }} links={!isOutside(node.props.to ?? '')} />
    case 'Tag':
      return <MarkView session={session} mark={{ kind: 'tag', ...node.props }} links={!isOutside(node.props.to ?? '')} />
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
          className={formClass}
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
    case 'Notice':
      return <RemoteNotice session={session} id={id} props={node.props} events={node.events} />
    case 'CommandPicker':
      return <RemoteCommandPicker session={session} id={id} from={from} props={node.props} events={node.events} />
    case 'RichText':
      return <RichTextPart session={session} id={id} props={node.props} events={node.events} />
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
    case 'ColourField':
      return <RemoteColourField session={session} id={id} props={node.props} events={node.events} />
    case 'Chart':
    case 'Calendar':
    case 'Graph':
    case 'Timeline':
      return (
        <RemoteDrawing session={session} id={id} node={node}>
          {children}
        </RemoteDrawing>
      )
    case 'MailBody':
      return (
        <Suspense fallback={<div className="h-40 w-full" />}>
          <RemoteMailBody plugin={session.plugin.id} message={node.props.message} />
        </Suspense>
      )
    case 'CallRoom':
      return <RemoteCall session={session} id={id} props={node.props} listens={listens} />
    case 'PeopleField':
      return <RemotePeopleField session={session} id={id} props={node.props} events={node.events} />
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
