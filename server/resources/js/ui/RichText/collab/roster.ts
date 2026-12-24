import type { CollabMember } from './room'

const isWriter = (member: CollabMember) => member.state?.includes('"w":true') === true

export function rankOf(members: readonly CollabMember[], self: string): number {
  const writers = members.filter(isWriter).map(({ member }) => member)
  return Math.max(0, [...writers].sort().indexOf(self))
}

export const writesAlone = (members: readonly CollabMember[], self: string): boolean => !members.some((member) => member.member !== self && isWriter(member))
