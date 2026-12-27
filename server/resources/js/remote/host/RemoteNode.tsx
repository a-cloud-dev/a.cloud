import { useSyncExternalStore, type ReactNode } from 'react'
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
import { isOutside } from '@a-cloud/ui/outside'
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
import { NavItemPart } from './navItem.tsx'
import { IconButtonPart, NavActionPart, NavSectionPart, PageFrame, TabsPart } from './shell.tsx'
import { SidePanelPart } from './sidePanel.tsx'
import { sends } from './part.ts'
import type { Session } from './session.ts'
import { RemoteBanner } from './covers.tsx'
import { RemotePrint, RichTextPart } from './lazyParts.tsx'
import { RemoteCrumbs } from './crumbs.tsx'
import { RemoteDiff } from './diff.tsx'
import { RemoteSurface } from './surface.tsx'
import { RemoteDrawing } from './drawings.tsx'
import { PartBoundary } from './PartBoundary.tsx'
import { RemoteFileActions } from './fileActions.tsx'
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
  const node = useSyncExternalStore(session.subscribe, () => session.node(id))
  if (!node) return null
  const children = node.children.map((child) => (typeof child === 'string' ? child : <RemoteNode key={child} session={session} id={child} />))

  switch (node.type) {
    case 'FileActions':
      return <RemoteFileActions session={session} node={node} />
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
        <RemoteList session={session} node={node} draw={(row) => (typeof row === 'string' ? row : <RemoteNode key={row} session={session} id={row} />)} />
      )
    case 'ListItem':
      return <RemoteListItem session={session} node={node}>{children}</RemoteListItem>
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
      return <RemoteTextField session={session} node={node} />
    case 'Select':
      return <RemoteSelect session={session} node={node} />
    case 'MultiSelectField':
      return <RemoteMultiSelect session={session} node={node} />
    case 'TimeField':
      return <RemoteTimeField session={session} node={node} />
    case 'DateField':
      return <RemoteDateField session={session} node={node} />
    case 'Properties':
      return <Properties label={node.props.label}>{children}</Properties>
    case 'Property':
      return (
        <Property label={node.props.label} href={linkOf(session, node.props.to)} after={node.props.copy ? <CopyButton text={node.props.copy} /> : undefined}>
          <InProperty value>{children}</InProperty>
        </Property>
      )
    case 'SearchField':
      return <RemoteSearchField session={session} node={node} />
    case 'ToggleChip':
      return <RemoteToggleChip session={session} node={node} />
    case 'Spacer':
      return <Spacer />
    case 'Checkbox':
      return <RemoteCheckbox session={session} node={node} />
    case 'Button':
      return (
        <RemoteButton session={session} node={node}>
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
            if (session.uploads.count() === 0) sends(session, node)('submit')?.()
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
        <RemoteDialog session={session} node={node}>
          {footed(session, node.children, children)}
        </RemoteDialog>
      )
    case 'FilePicker':
      return <RemoteFilePicker session={session} node={node} />
    case 'Menu':
      return <RemoteMenu session={session} node={node} />
    case 'Switch':
      return <RemoteSwitch session={session} node={node} />
    case 'Empty':
      return <RemoteEmpty session={session} node={node}>{children}</RemoteEmpty>
    case 'Toast':
      return <RemoteToast session={session} node={node} />
    case 'Notice':
      return <RemoteNotice session={session} node={node} />
    case 'CommandPicker':
      return <RemoteCommandPicker session={session} node={node} />
    case 'RichText':
      return <RichTextPart session={session} node={node} />
    case 'Board':
      return <BoardPart session={session} node={node} />
    case 'Table':
      return <RemoteTable session={session} node={node} />
    case 'TitleField':
      return <RemoteTitleField session={session} node={node} />
    case 'Tree':
      return <RemoteTree session={session} node={node} />
    case 'Banner':
      return <RemoteBanner session={session} node={node} />
    case 'Crumbs':
      return <RemoteCrumbs session={session} node={node} />
    case 'Diff':
      return <RemoteDiff session={session} node={node} />
    case 'Callout':
      return (
        <Callout tone={node.props.tone} title={node.props.title}>
          {children}
        </Callout>
      )
    case 'ColourField':
      return <RemoteColourField session={session} node={node} />
    case 'Chart':
    case 'Calendar':
    case 'Graph':
    case 'MonthPicker':
    case 'Timeline':
      return (
        <RemoteDrawing session={session} node={node}>
          {children}
        </RemoteDrawing>
      )
    case 'Print':
      return (
        <RemotePrint session={session} node={node}>
          {children}
        </RemotePrint>
      )
    case 'PeopleField':
      return <RemotePeopleField session={session} node={node} />
    case 'NameField':
      return <RemoteNameField session={session} node={node} />
    case 'Surface':
      return <RemoteSurface session={session} node={node} />
    case 'FileField':
    case 'Image':
    case 'FileLink':
    case 'WhenVisible':
    case 'Hotkey':
    case 'Popover':
    case 'DropArea':
      return (
        <RemoteExtra session={session} node={node}>
          {children}
        </RemoteExtra>
      )
  }
}
