import type { ShareTargets } from '@/types/api'
import type { AccessTarget } from '@/ui/AccessDialog'

type Grantee = { kind: 'user' | 'group'; id: number }

export function keyOf({ kind, id }: Grantee): string {
  return `${kind}-${id}`
}

export function granteeOf(key: string): Grantee | null {
  const match = /^(user|group)-(\d+)$/.exec(key)
  return match ? { kind: match[1] === 'group' ? 'group' : 'user', id: Number(match[2]) } : null
}

export const noteOf = ({ title, department, username }: ShareTargets['people'][number]): string => [title || department, username].filter((part) => part !== '').join(' · ')

export function personTargets(people: ShareTargets['people'], taken: ReadonlySet<string>): AccessTarget[] {
  return people.map((person): AccessTarget => ({ key: keyOf({ kind: 'user', id: person.id }), name: person.displayName, note: noteOf(person), picture: 'person' })).filter(({ key }) => !taken.has(key))
}

export function groupTargets(groups: ShareTargets['groups'], taken: ReadonlySet<string>, note?: (members: number) => string): AccessTarget[] {
  return groups.map((group): AccessTarget => ({ key: keyOf({ kind: 'group', id: group.id }), name: group.name, note: note?.(group.memberCount), picture: note ? 'group' : 'none' })).filter(({ key }) => !taken.has(key))
}
