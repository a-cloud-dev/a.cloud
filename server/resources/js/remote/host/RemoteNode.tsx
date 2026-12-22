import { useSyncExternalStore, type ReactNode } from 'react'
import { Head } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Board } from '@/ui/Board'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Empty } from '@/ui/Empty'
import { Item, List } from '@/ui/List'
import { Page } from '@/ui/Page'
import { Section } from '@/ui/Section'
import { RemoteDialog } from './RemoteDialog.tsx'
import { RemoteExtra } from './extras.tsx'
import { RemoteCheckbox, RemoteSelect, RemoteTextField } from './fields.tsx'
import type { Session } from './session.ts'

export function RemoteNode({ session, id }: { session: Session; id: number }): ReactNode {
  const t = useT()
  const node = useSyncExternalStore(session.subscribe, () => session.node(id))
  if (!node) return null
  const listens = (name: string) => node.events.includes(name)
  const press = (name: string) => (listens(name) ? () => void session.emit(id, name, null) : undefined)
  const children = node.children.map((child) => (typeof child === 'string' ? child : <RemoteNode key={child} session={session} id={child} />))
  const from = t('plugin.from', { name: session.plugin.name })

  switch (node.type) {
    case 'Page':
      return (
        <>
          <Head title={node.props.title} />
          <Page title={node.props.title} lead={node.props.lead ? `${from}. ${node.props.lead}` : from}>
            <div className="flex min-w-0 flex-col gap-4">{children}</div>
          </Page>
        </>
      )
    case 'Section':
      return (
        <Section title={node.props.title} hint={node.props.hint}>
          {children}
        </Section>
      )
    case 'List':
      if (children.length === 0) return node.props.empty ? <Empty layout="note" title={node.props.empty} /> : null
      return <List label={node.props.label}>{children}</List>
    case 'ListItem': {
      const href = node.props.to === undefined ? undefined : (session.link(node.props.to) ?? undefined)
      return <Item title={node.props.title} description={node.props.description} meta={node.props.meta} href={href} onClick={press('press')} />
    }
    case 'TextField':
      return <RemoteTextField session={session} id={id} props={node.props} listens={listens('change')} />
    case 'Select':
      return <RemoteSelect session={session} id={id} props={node.props} listens={listens('change')} />
    case 'Checkbox':
      return <RemoteCheckbox session={session} id={id} props={node.props} listens={listens('change')} />
    case 'Button':
      return (
        <Button variant={node.props.variant ?? 'outlined'} type={node.props.type} disabled={node.props.disabled} onClick={press('press')}>
          {children}
        </Button>
      )
    case 'Form':
      return (
        <form
          aria-label={node.props.label}
          className="flex w-full max-w-xl flex-col items-start gap-3"
          onSubmit={(event) => {
            event.preventDefault()
            press('submit')?.()
          }}
        >
          {node.props.error ? <Callout tone="danger">{node.props.error}</Callout> : null}
          {children}
        </form>
      )
    case 'Dialog':
      return (
        <RemoteDialog session={session} from={from} props={node.props} close={press('close')}>
          {children}
        </RemoteDialog>
      )
    case 'Board':
      return (
        <Board
          label={node.props.label}
          help={t('plugin.board.help')}
          announce={(card, column, position) => t('plugin.board.target', { card, column, position })}
          columns={node.props.columns}
          cards={node.props.cards}
          onMove={listens('move') ? (move) => void session.emit(id, 'move', move) : undefined}
        />
      )
    case 'FileField':
    case 'Image':
    case 'FileLink':
    case 'WhenVisible':
    case 'Hotkey':
    case 'Popover':
      return (
        <RemoteExtra session={session} id={id} node={node}>
          {children}
        </RemoteExtra>
      )
  }
}
