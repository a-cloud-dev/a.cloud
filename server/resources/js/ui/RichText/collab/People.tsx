import { Avatar } from '../../Avatar'
import styles from './CollabText.module.css'
import { colorOf } from './presence'
import type { CollabMember } from './room'

export function People({ members, self }: { members: readonly CollabMember[]; self: string }) {
  const me = members.find((member) => member.member === self)?.person
  const others = new Map(members.filter((member) => member.person !== me).map((member) => [member.person, member.name]))
  return (
    <div className={styles.people}>
      {[...others].map(([person, name]) => (
        <Avatar key={person} size={24} name={name} label={name} color={colorOf(person)} />
      ))}
    </div>
  )
}
