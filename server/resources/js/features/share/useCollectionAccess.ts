import { useReducer, useState } from 'react'
import type { CollectionShare, CreateCollectionShare, ShareRole, ShareTargets } from '@/types/api'
import type { AccessDialogProps, AccessTarget } from '@/ui/AccessDialog'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'
import { granteeOf, groupTargets, keyOf, personTargets } from './targets'
import { useShareTargets } from './useShareTargets'

export type CollectionSharesApi = {
  list: () => Promise<CollectionShare[]>
  create: (body: CreateCollectionShare) => Promise<CollectionShare>
  update: (id: number, role: ShareRole) => Promise<unknown>
  remove: (id: number) => Promise<unknown>
}

type Shares = readonly CollectionShare[]
type State = { phase: AccessDialogProps['state']; shares: Shares }
type Change = { phase: 'loading' | 'denied' | 'failed' } | { change: (shares: Shares) => Shares }

function reduce(state: State, next: Change): State {
  return 'phase' in next ? { phase: next.phase, shares: [] } : { phase: 'ready', shares: next.change(state.shares) }
}

function targetOf({ grantee }: CollectionShare): AccessTarget {
  return grantee.kind === 'user' ? { key: keyOf({ kind: 'user', id: grantee.person.id }), name: grantee.person.displayName, picture: 'person' } : { key: keyOf(grantee), name: grantee.name, picture: 'group' }
}

type Params = {
  id: string
  api: CollectionSharesApi
  roles: readonly ShareRole[]
  defaultRole: ShareRole
  onFailure: () => void
  phaseOf: (cause: unknown) => 'ready' | 'denied' | 'failed'
}

type Access = Pick<AccessDialogProps, 'state' | 'entries' | 'query' | 'newRole' | 'onQuery' | 'onNewRole' | 'onAdd' | 'onRole' | 'onRemove'> & {
  onRetry: () => void
  people: AccessTarget[]
  groups: AccessTarget[]
  offered: (targets: ShareTargets) => AccessTarget[]
}

export function useCollectionAccess({ id, api, roles, defaultRole, onFailure, phaseOf }: Params): Access {
  const [{ phase, shares }, dispatch] = useReducer(reduce, { phase: 'loading', shares: [] })
  const [query, onQuery] = useState('')
  const [picked, setPicked] = useState<ShareRole | null>(null)
  const newRole = picked ?? defaultRole
  const targets = useShareTargets(query.trim())
  const load = () => {
    dispatch({ phase: 'loading' })
    api.list().then(
      (listed) => dispatch({ change: () => listed }),
      (cause: unknown) => {
        const next = phaseOf(cause)
        if (next === 'ready') {
          dispatch({ change: () => [] })
          onFailure()
        } else dispatch({ phase: next })
      },
    )
  }
  useLoadOnChange(id, load)
  const roleOf = (value: string) => roles.find((role) => role === value)
  const shareOf = (key: string) => shares.find((share) => targetOf(share).key === key)
  const taken = new Set(shares.map((share) => targetOf(share).key))
  const offered = ({ groups }: ShareTargets) => groupTargets(groups, taken)
  return {
    state: phase,
    entries: shares.map((share) => ({ ...targetOf(share), role: share.role })),
    query,
    newRole,
    people: personTargets(targets.people, taken),
    groups: offered(targets),
    offered,
    onQuery,
    onNewRole: (value) => setPicked(roleOf(value) ?? null),
    onAdd: (key) => {
      const grantee = granteeOf(key)
      if (!grantee) return
      api.create({ grantee, role: newRole }).then((created) => {
        dispatch({ change: (current) => [...current.filter((share) => share.id !== created.id), created] })
        onQuery('')
      }, onFailure)
    },
    onRole: (key, value) => {
      const share = shareOf(key)
      const role = roleOf(value)
      if (share && role) api.update(share.id, role).then(() => dispatch({ change: (current) => current.map((other) => (other.id === share.id ? { ...other, role } : other)) }), onFailure)
    },
    onRemove: (key) => {
      const share = shareOf(key)
      if (share) api.remove(share.id).then(() => dispatch({ change: (current) => current.filter((other) => other.id !== share.id) }), onFailure)
    },
    onRetry: load,
  }
}
