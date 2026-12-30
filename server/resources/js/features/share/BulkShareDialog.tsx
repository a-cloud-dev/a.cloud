import { useReducer } from 'react'
import type { FileEntry, Role } from '@/types/api'
import { httpApi } from '@/http/client'
import { tNowPlural, useT } from '@/i18n'
import { Avatar } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { TextField } from '@/ui/Fields'
import { RowButton, Select } from '@/ui/kit'
import { notify } from '@/ui/dom/snackbar'
import { useDebounced } from '@/ui/hooks/debounce'
import { GroupBadge } from '@/ui/access/GroupBadge'
import { roleOptions } from './roles'
import { noteOf } from './targets'
import { useShareTargets } from './useShareTargets'

type Props = { entries: readonly FileEntry[]; onClose: () => void }
type Draft = { q: string; role: Role; busy: boolean }
const merge = (state: Draft, change: Partial<Draft>): Draft => ({ ...state, ...change })

type Grantee = { kind: 'user' | 'group'; id: number; name: string }

async function shareAll(entries: readonly FileEntry[], grantee: Grantee, role: Role): Promise<number> {
  const results = await Promise.allSettled(entries.map((entry) => httpApi.createShare(entry.id, { grantee: { kind: grantee.kind, id: grantee.id }, role, expiresAt: null, password: null })))
  return results.filter((result) => result.status === 'fulfilled').length
}

export default function BulkShareDialog({ entries, onClose }: Props) {
  const t = useT()
  const [draft, patch] = useReducer(merge, { q: '', role: 'viewer', busy: false })
  const debounced = useDebounced(draft.q.trim(), 160)
  const targets = useShareTargets(debounced)
  const owners = new Set(entries.map((entry) => entry.owner.id))
  const people = targets.people.filter((person) => !owners.has(person.id))
  const choose = (grantee: Grantee) => {
    patch({ busy: true })
    void shareAll(entries, grantee, draft.role).then((done) => {
      notify(tNowPlural('share.bulk.done', done, { name: grantee.name }))
      onClose()
    })
  }
  return (
    <Dialog onClose={onClose} title={t.plural('share.bulk.title', entries.length)} width={480} actions={<Button variant="filled" onClick={onClose}>{t('common.cancel')}</Button>}>
      <div className="flex items-end gap-2">
        <TextField label={t('share.addPeople')} value={draft.q} autoComplete="off" disabled={draft.busy} onChange={(event) => patch({ q: event.target.value })} />
        <Select label={t('share.role')} value={draft.role} onChange={(next) => patch({ role: next === 'editor' ? 'editor' : 'viewer' })} options={roleOptions(t)} field />
      </div>
      {debounced.length > 0 ? (
        <ul role="listbox" aria-label={t('share.suggestions')} className="scroll-thin mt-2 max-h-56 overflow-y-auto p-0">
          {people.map((person) => (
            <li key={`u${person.id}`} role="option" aria-selected={false}>
              <RowButton className="h-12 gap-3 px-2" disabled={draft.busy} onClick={() => choose({ kind: 'user', id: person.id, name: person.displayName })}>
                <Avatar name={person.displayName} id={person.id} size={32} />
                <span className="grid min-w-0 text-left">
                  <span className="truncate text-sm">{person.displayName}</span>
                  <span className="truncate text-xs text-muted-foreground">{noteOf(person)}</span>
                </span>
              </RowButton>
            </li>
          ))}
          {targets.groups.map((group) => (
            <li key={`g${group.id}`} role="option" aria-selected={false}>
              <RowButton className="h-12 gap-3 px-2" disabled={draft.busy} onClick={() => choose({ kind: 'group', id: group.id, name: group.name })}>
                <GroupBadge />
                <span className="truncate text-sm">{group.name}</span>
              </RowButton>
            </li>
          ))}
        </ul>
      ) : null}
    </Dialog>
  )
}
