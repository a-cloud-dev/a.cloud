import { useState } from 'react'
import { SmilePlusIcon } from 'lucide-react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { EmojiPicker } from '@/ui/EmojiPicker'
import { ToggleChip } from '@/ui/kit'
import { sends, type PartProps } from './part.ts'

type Given = PropsOf<'Reactions'>['given'][number]

export default function RemoteReactions({ session, node }: PartProps<'Reactions'>) {
  const { given, disabled = false } = node.props
  const t = useT()
  const [isOpen, setOpen] = useState(false)
  const react = sends(session, node)('react', (sign: string, wanted: boolean) => ({ sign, given: wanted }))
  const labelOf = ({ sign, count, people = [] }: Given) => (people.length === 0 ? `${sign} ${count}` : t('emoji.given', { sign, count, people: people.join(', ') }))
  const choose = (sign: string) => {
    setOpen(false)
    if (!given.some((one) => one.sign === sign && one.mine)) react?.(sign, true)
  }
  if (given.length === 0 && !react) return null
  return (
    <div className="flex flex-wrap items-center gap-1">
      {given.map((one) => (
        <ToggleChip key={one.sign} label={labelOf(one)} pressed={one.mine === true} disabled={disabled || !react} onChange={(wanted) => react?.(one.sign, wanted)} face={<span className="tabular-nums">{one.sign} {one.count}</span>} />
      ))}
      {react ? <EmojiPicker open={isOpen} onOpenChange={setOpen} onChoose={choose} trigger={<IconButton icon={SmilePlusIcon} label={t('emoji.react')} disabled={disabled} />} /> : null}
    </div>
  )
}
