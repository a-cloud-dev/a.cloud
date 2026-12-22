import { useReducer } from 'react'
import { Icon } from '@/ui/Icon'
import { lazyView } from '@/ui/lazyView'
import { SideList, type SideEntry } from '@/ui/SideList'
import { contactsApi } from '../data/contactsApi'
import { STARRED } from '../model/display'
import { addPendingLabel, mergeLabels, removePendingLabel, usePendingLabels } from '../model/pendingLabels'
import { hrefOf, listView } from '../model/route'
import { useContactActions } from '../state/actions'
import { refresh, useContacts } from '../state/context'
import { ConfirmDialog } from './ConfirmDialog'
import { LabelDialog } from './LabelDialog'
import { BookUserIcon, FileUpIcon, SparklesIcon, StarIcon, TagIcon, UserIcon, UsersIcon } from 'lucide-react'

const BookShareDialog = lazyView(() => import('./BookShareDialog').then((module) => module.BookShareDialog), null)

type Dialog =
  | { kind: 'none' }
  | { kind: 'newLabel' | 'newBook' }
  | { kind: 'share'; id: string }
  | { kind: 'renameLabel' | 'deleteLabel'; name: string }
  | { kind: 'renameBook' | 'deleteBook'; name: string; id: string }

const NONE: Dialog = { kind: 'none' }

export function Sidebar() {
  const { t, go, view, books, counts } = useContacts()
  const actions = useContactActions()
  const pending = usePendingLabels()
  const [dialog, setDialog] = useReducer((_: Dialog, next: Dialog) => next, NONE)
  const known = new Map(counts.labels.map((label) => [label.name, label.count]))
  const labels = mergeLabels([...known.keys()].filter((name) => name !== STARRED), pending)
  const list = view.kind === 'list' ? view : null
  const activeLabel = list?.label ?? null
  const activeBook = list?.book ?? null
  const close = () => setDialog(NONE)
  const glyph = (icon: Parameters<typeof Icon>[0]['icon']) => <Icon icon={icon} size={16} />
  const place = (key: 'all' | 'starred' | 'merge' | 'import'): SideEntry => {
    switch (key) {
      case 'all':
        return { id: key, label: t('con.nav.all'), icon: glyph(BookUserIcon), href: hrefOf(listView()), active: list !== null && !activeLabel && !activeBook, count: counts.total }
      case 'starred':
        return { id: key, label: t('con.starred'), icon: glyph(StarIcon), href: hrefOf(listView({ label: STARRED })), active: activeLabel === STARRED }
      case 'merge':
        return { id: key, label: t('con.nav.merge'), icon: glyph(SparklesIcon), href: hrefOf({ kind: 'merge', book: null }), active: view.kind === 'merge' }
      case 'import':
        return { id: key, label: t('con.nav.import'), icon: glyph(FileUpIcon), href: hrefOf({ kind: 'import', book: null }), active: view.kind === 'import' }
    }
  }
  const labelEntries: SideEntry[] = labels.map((name) => ({
    id: name,
    label: name,
    icon: glyph(TagIcon),
    href: hrefOf(listView({ label: name })),
    active: activeLabel === name,
    count: known.get(name) ?? 0,
    menuLabel: t('con.moreFor', { name }),
    menu: [
      { id: 'rename', label: t('con.label.rename'), onSelect: () => setDialog({ kind: 'renameLabel', name }) },
      { id: 'delete', label: t('con.label.delete'), danger: true, onSelect: () => setDialog({ kind: 'deleteLabel', name }) },
    ],
  }))
  const bookEntries: SideEntry[] = books.map((book) => ({
    id: book.id,
    label: book.owner ? t('con.book.owner', { name: book.name, owner: book.owner }) : book.name,
    icon: glyph(book.owner ? UsersIcon : UserIcon),
    href: hrefOf(listView({ book: book.id })),
    active: activeBook === book.id,
    menuLabel: t('con.moreFor', { name: book.name }),
    menu: [
      ...(book.rights.mayAdmin ? [{ id: 'share', label: t('con.share'), onSelect: () => setDialog({ kind: 'share', id: book.id }) }, { id: 'rename', label: t('con.book.rename'), onSelect: () => setDialog({ kind: 'renameBook', name: book.name, id: book.id }) }] : []),
      { id: 'export', label: t('con.export.book'), onSelect: () => actions.exportContacts(book.id) },
      ...(book.rights.mayDelete && !book.isDefault ? [{ id: 'delete', label: t('con.book.delete'), danger: true, onSelect: () => setDialog({ kind: 'deleteBook', name: book.name, id: book.id }) }] : []),
    ],
  }))
  const sharing = dialog.kind === 'share' ? books.find((book) => book.id === dialog.id) : undefined

  const submitLabel = (name: string) => {
    const from = dialog.kind === 'renameLabel' ? dialog.name : null
    close()
    if (from === null) {
      addPendingLabel(pending, name)
      go(listView({ label: name }))
      return
    }
    if (known.has(from)) void actions.renameLabel(from, name)
    removePendingLabel(pending, from)
    addPendingLabel(pending.filter((entry) => entry !== from), name)
  }
  const submitBook = (name: string) => {
    const target = dialog.kind === 'renameBook' ? dialog.id : undefined
    close()
    void (target ? contactsApi.renameBook(target, name) : contactsApi.createBook(name)).then(() => refresh(true), actions.failure)
  }
  const dropLabel = () => {
    if (dialog.kind !== 'deleteLabel') return
    const { name } = dialog
    close()
    removePendingLabel(pending, name)
    void actions.deleteLabel(name)
    if (activeLabel === name) go(listView(), true)
  }
  const dropBook = () => {
    if (dialog.kind !== 'deleteBook') return
    const { id } = dialog
    close()
    void contactsApi.deleteBook(id).then(() => {
      go(listView(), true)
      refresh(true)
    }, actions.failure)
  }

  return (
    <nav aria-label={t('con.nav.label')} className="flex flex-col pt-1">
      <SideList items={(['all', 'starred', 'merge', 'import'] as const).map(place)} />
      <SideList title={t('con.nav.labels')} add={{ label: t('con.label.new'), onClick: () => setDialog({ kind: 'newLabel' }) }} items={labelEntries} />
      <SideList title={t('con.nav.books')} add={{ label: t('con.book.new'), onClick: () => setDialog({ kind: 'newBook' }) }} items={bookEntries} />
      <LabelDialog
        open={dialog.kind === 'newLabel' || dialog.kind === 'renameLabel'}
        title={dialog.kind === 'renameLabel' ? t('con.label.rename') : t('con.label.new')}
        initial={dialog.kind === 'renameLabel' ? dialog.name : ''}
        confirm={dialog.kind === 'renameLabel' ? t('con.save') : t('con.label.create')}
        taken={labels}
        onClose={close}
        onSubmit={submitLabel}
      />
      <ConfirmDialog open={dialog.kind === 'deleteLabel'} title={t('con.label.delete')} body={t('con.label.deleteBody', { name: dialog.kind === 'deleteLabel' ? dialog.name : '' })} confirm={t('con.delete')} onClose={close} onConfirm={dropLabel} />
      <LabelDialog
        open={dialog.kind === 'newBook' || dialog.kind === 'renameBook'}
        title={dialog.kind === 'renameBook' ? t('con.book.rename') : t('con.book.new')}
        fieldLabel={t('con.book.name')}
        initial={dialog.kind === 'renameBook' ? dialog.name : ''}
        confirm={dialog.kind === 'renameBook' ? t('con.save') : t('con.label.create')}
        taken={books.map((book) => book.name)}
        onClose={close}
        onSubmit={submitBook}
      />
      {sharing ? <BookShareDialog book={sharing} onClose={close} /> : null}
      <ConfirmDialog open={dialog.kind === 'deleteBook'} title={t('con.book.delete')} body={t('con.book.deleteBody', { name: dialog.kind === 'deleteBook' ? dialog.name : '' })} confirm={t('con.delete')} onClose={close} onConfirm={dropBook} />
    </nav>
  )
}
