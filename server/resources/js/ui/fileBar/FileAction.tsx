import type { ComponentProps } from 'react'
import type { FileBarPlainAction } from '@a-cloud/ui/filebar'
import { Button, IconButton, Tip } from '../Button'
import { Menu } from '../Menu'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import { itemEntries, shownKeys, spokenKeys } from './entries'
import { useFileValue, useFileValues, type OpenFile } from './state'

type Props = { file: OpenFile; action: FileBarPlainAction; worded?: boolean }

export function FileAction({ file, action, worded }: Props) {
  const { disabled, pressed, count } = useFileValue(file.state, action.id)
  if (action.items) return <MenuAction file={file} action={action} worded={worded} />
  const keys = { 'aria-pressed': pressed, 'aria-keyshortcuts': spokenKeys(action.keys), onClick: () => file.press(action.id) }
  if (worded) {
    const button = <WordButton action={action} disabled={disabled} count={count} {...keys} />
    return action.keys ? <Tip label={action.label} shortcut={shownKeys(action.keys)}>{button}</Tip> : button
  }
  return (
    <IconButton
      icon={PLUGIN_ICON_GLYPHS[action.icon]}
      label={action.label}
      disabled={disabled}
      count={count}
      shortcut={shownKeys(action.keys)}
      {...keys}
    />
  )
}

type WordProps = Omit<ComponentProps<typeof Button>, 'icon' | 'endIcon'> & { action: FileBarPlainAction; count?: number }

function WordButton({ action, count, ...rest }: WordProps) {
  return (
    <Button variant="filled" className="ml-2" icon={PLUGIN_ICON_GLYPHS[action.icon]} {...rest}>
      {count ? `${action.label} ${count}` : action.label}
    </Button>
  )
}

function MenuAction({ file, action, worded }: Props) {
  const values = useFileValues(file.state)
  const { disabled, count } = values.get(action.id) ?? {}
  const trigger = worded ? <WordButton action={action} disabled={disabled} count={count} /> : <IconButton icon={PLUGIN_ICON_GLYPHS[action.icon]} label={action.label} disabled={disabled} count={count} />
  return <Menu align="end" trigger={trigger} entries={itemEntries(action.items ?? [], values, file.press)} />
}
