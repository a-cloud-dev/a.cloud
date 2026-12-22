import { useState } from 'react'
import type { FileEntry, Role, ShareView } from '@/types/api'
import { httpApi } from '@/http/client'
import { urls, withQuery } from '@/http/url'
import { useLocale, useT } from '@/i18n'
import { toApiTime } from '@/i18n/format'
import { failureText } from '@/i18n/serverErrors'
import { AccessDialog, type AccessEntry, type AccessLinkChange } from '@/ui/AccessDialog'
import { copyLink } from '@/ui/hooks/clipboard'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { useDebounced } from '@/ui/hooks/useDebounced'
import { dateInputValue, expiryFromInput } from './expiry'
import { roleOptions } from './roles'
import { granteeOf, groupTargets, keyOf, personTargets } from './targets'
import { useShareList } from './useShareList'
import { useShareTargets } from './useShareTargets'

type Props = { entry: FileEntry; onClose: () => void }
type Changes = Partial<{ role: Role; expiresAt: number | null; password: { kind: 'set'; password: string } | { kind: 'clear' } }>

const roleOf = (value: string): Role => (value === 'editor' ? 'editor' : 'viewer')

function entryOf({ grantee, role }: ShareView, group: string): AccessEntry | null {
  if (grantee.kind === 'link') return null
  return grantee.kind === 'user'
    ? { key: keyOf({ kind: 'user', id: grantee.person.id }), name: grantee.person.displayName, note: grantee.person.username, picture: 'person', role }
    : { key: keyOf({ kind: 'group', id: grantee.id }), name: grantee.name, note: group, picture: 'group', role }
}

function changesOf(change: Exclude<AccessLinkChange, { kind: 'open' }>): Changes {
  if (change.kind === 'role') return { role: roleOf(change.role) }
  if (change.kind === 'expires') return { expiresAt: change.expires === null ? null : expiryFromInput(change.expires) }
  return { password: change.password === null ? { kind: 'clear' } : { kind: 'set', password: change.password } }
}

export default function ShareDialog({ entry, onClose }: Props) {
  const t = useT()
  const locale = useLocale()
  const list = useShareList(entry.id)
  const [query, setQuery] = useState('')
  const [role, setRole] = useState<Role>('viewer')
  const settled = useDebounced(query.trim(), 160)
  const targets = useShareTargets(settled)
  const fail = (failure: unknown) => notifyError(failureText(t, failure))
  const group = t('share.group')
  const entries = list.shares.map((share) => entryOf(share, group)).filter((item) => item !== null)
  const shareOf = (key: string) => list.shares.find((share) => entryOf(share, group)?.key === key)
  const link = list.shares.find((share) => share.grantee.kind === 'link')
  const save = (share: ShareView, changes: Changes) => {
    httpApi
      .updateShare(share.id, {
        role: changes.role ?? share.role,
        expiresAt: changes.expiresAt === undefined ? share.expiresAt : changes.expiresAt,
        password: changes.password ?? { kind: 'keep' },
      })
      .then(list.replace, fail)
  }
  const remove = (share: ShareView) => {
    httpApi.deleteShare(share.id).then(() => list.remove(share.id), fail)
  }
  const changeLink = (change: AccessLinkChange) => {
    if (change.kind !== 'open') {
      if (link) save(link, changesOf(change))
    } else if (change.isOpen) httpApi.createShare(entry.id, { grantee: { kind: 'link' }, role: 'viewer', expiresAt: null, password: null }).then(list.add, fail)
    else if (link) remove(link)
  }
  const add = (key: string) => {
    const grantee = granteeOf(key)
    if (!grantee) return
    httpApi.createShare(entry.id, { grantee, role, expiresAt: null, password: null }).then((share) => {
      list.add(share)
      setQuery('')
    }, fail)
  }
  const address = link?.grantee.kind === 'link' ? link.grantee.url : entry.isDir ? urls.folder(entry.id) : withQuery('/files/search', { q: entry.name, open: entry.id })
  const taken = new Set([keyOf({ kind: 'user', id: entry.owner.id }), ...entries.map((item) => item.key)])
  return (
    <AccessDialog
      title={t('share.title', { name: entry.name })}
      locale={locale}
      state={list.loaded ? 'ready' : 'loading'}
      roles={roleOptions(t)}
      labels={{
        add: t('share.addPeople'),
        role: t('share.role'),
        roleOf: t('share.roleFor'),
        remove: t('share.remove'),
        done: t('share.done'),
        people: t('share.peopleWithAccess'),
        owner: t('share.owner'),
        suggestions: t('share.suggestions'),
        noMatches: t('share.noMatches'),
        loading: t('common.loading'),
        link: {
          title: t('share.generalAccess'),
          closed: t('share.restricted'),
          closedHint: t('share.restrictedHint'),
          open: t('share.anyoneWithLink'),
          openHint: t('share.anyoneHint'),
          expires: t('share.expires'),
          pickDate: t('share.pickDate'),
          protect: t('share.passwordProtect'),
          newPassword: t('share.newPassword'),
          changePassword: t('share.passwordChange'),
          save: t('common.save'),
          copy: t('share.copyLink'),
        },
      }}
      owner={{ key: 'owner', name: entry.owner.displayName, note: entry.owner.username, picture: 'person' }}
      entries={entries}
      query={query}
      matches={settled === '' ? null : [...personTargets(targets.people, taken), ...groupTargets(targets.groups, taken, (count) => t.plural('share.members', count))]}
      newRole={role}
      link={{
        isOpen: link !== undefined,
        role: link?.role ?? 'viewer',
        expires: dateInputValue(link?.expiresAt ?? null) || null,
        earliest: dateInputValue(toApiTime(new Date())),
        hasPassword: link?.grantee.kind === 'link' && link.grantee.hasPassword,
      }}
      onQuery={setQuery}
      onNewRole={(value) => setRole(roleOf(value))}
      onAdd={add}
      onRole={(key, value) => {
        const share = shareOf(key)
        if (share) save(share, { role: roleOf(value) })
      }}
      onRemove={(key) => {
        const share = shareOf(key)
        if (share) remove(share)
      }}
      onLink={changeLink}
      onCopyLink={() => void copyLink(address).then((ok) => (ok ? notify(t('share.linkCopied')) : notifyError(t('error.generic'))))}
      onClose={onClose}
    />
  )
}
