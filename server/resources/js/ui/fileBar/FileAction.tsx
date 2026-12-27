import type { ComponentProps } from 'react'
import { Button, IconButton, IconLink, Tip } from '../Button'
import { Menu } from '../Menu'
import { MenuArrow } from '../MenuButton'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import { itemEntries, shownKeys, spokenKeys } from './entries'
import { useFileValue, useFileValues, type BarAction, type BarTarget } from './state'

type Props = { target: BarTarget; action: BarAction; worded?: boolean; solid?: boolean }

export function FileAction({ target, action, worded, solid }: Props) {
  const { disabled, pressed, count } = useFileValue(target.state, action.id)
  if (action.items) return <MenuAction target={target} action={action} worded={worded} />
  const keys = { 'aria-pressed': pressed, 'aria-keyshortcuts': spokenKeys(action.keys), onClick: () => target.press(action.id) }
  if (worded || !action.icon) {
    const button = <WordButton action={action} disabled={disabled} count={count} {...keys} />
    return action.keys ? <Tip label={action.label} shortcut={shownKeys(action.keys)}>{button}</Tip> : button
  }
  if (action.href !== undefined) return <IconLink href={action.href} target={action.target} icon={PLUGIN_ICON_GLYPHS[action.icon]} label={action.label} count={count} />
  return (
    <IconButton
      icon={PLUGIN_ICON_GLYPHS[action.icon]}
      label={action.label}
      disabled={disabled}
      count={count}
      filled={pressed && action.fills}
      className={solid ? 'ml-2 bg-primary text-primary-foreground hover:bg-primary/90 hover:text-primary-foreground' : undefined}
      shortcut={shownKeys(action.keys)}
      {...keys}
    />
  )
}

type WordProps = Omit<ComponentProps<typeof Button>, 'icon' | 'endIcon'> & { action: BarAction; count?: number }

function WordButton({ action, count, ...rest }: WordProps) {
  return (
    <Button variant={action.variant ?? 'filled'} className={action.main ? 'ml-2' : undefined} icon={action.icon && PLUGIN_ICON_GLYPHS[action.icon]} href={rest.disabled ? undefined : action.href} target={action.target} {...rest}>
      {count ? `${action.label} ${count}` : action.label}
      {action.items ? <MenuArrow quiet={action.variant === 'outlined'} /> : null}
    </Button>
  )
}

function MenuAction({ target, action, worded }: Props) {
  const values = useFileValues(target.state)
  const { disabled, count } = values.get(action.id) ?? {}
  const trigger = worded || !action.icon ? <WordButton action={action} disabled={disabled} count={count} /> : <IconButton icon={PLUGIN_ICON_GLYPHS[action.icon]} label={action.label} disabled={disabled} count={count} />
  return <Menu align="end" trigger={trigger} entries={itemEntries(action.items ?? [], values, target.press)} />
}
