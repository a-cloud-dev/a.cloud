import { useState } from 'react'
import { IconButton } from '@/ui/Button'
import { MenuButton } from '@/ui/MenuButton'
import { MomentDialog, MomentMenu } from '@/ui/MomentPicker'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import type { PartProps } from './part.ts'

export function RemoteMomentPicker({ session, node }: PartProps<'MomentPicker'>) {
  const { id, props, events } = node
  const { label, icon, choices, clock, open } = props
  const [dismissed, setDismissed] = useState<number | null>(null)
  const disabled = props.disabled || !events.includes('choose')
  const choose = (at: string) => session.emit(id, 'choose', at)
  if (open === undefined) {
    const trigger = icon ? <IconButton icon={PLUGIN_ICON_GLYPHS[icon]} label={label} tip={false} disabled={disabled} /> : <MenuButton disabled={disabled}>{label}</MenuButton>
    return <MomentMenu trigger={trigger} label={label} choices={choices} clock={clock} onChoose={choose} />
  }
  if (!open || (dismissed !== null && session.sequence() <= dismissed)) return null
  const leave = (tell: () => void) => () => {
    tell()
    setDismissed(session.sequence())
  }
  return (
    <MomentDialog
      label={label}
      choices={choices}
      clock={clock}
      onChoose={(at) => leave(() => choose(at))()}
      onClose={leave(() => (events.includes('close') ? session.emit(id, 'close', null) : undefined))}
    />
  )
}
