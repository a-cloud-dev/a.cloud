import type { AdminUser } from '@/types/api'

type Named = Pick<AdminUser, 'id' | 'displayName' | 'username' | 'title'>

export function nameAmong(people: readonly Named[], person: Named): string {
  const isShared = people.some((other) => other.id !== person.id && other.displayName === person.displayName)
  return isShared ? `${person.displayName} (${[person.title, person.username].filter((part) => part !== '').join(', ')})` : person.displayName
}
