import type { ComponentProps, MouseEvent, ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { closeNav } from './hooks/slot'
import { isOutside } from '@a-cloud/ui/outside'
import { OutsideLink } from './OutsideLink'

export type NavAim = { href?: string; onPress?: () => void; active: boolean; pressed?: boolean }

type Shared = Pick<ComponentProps<'a'>, 'aria-label' | 'title' | 'className' | 'onPointerEnter' | 'onDragEnter' | 'onDragOver' | 'onDragLeave' | 'onDrop'>
type Props = NavAim & Shared & { 'data-slot'?: string; children: ReactNode }

const opensElsewhere = (event: MouseEvent) => event.metaKey || event.ctrlKey || event.shiftKey || event.altKey

export function NavTarget({ href, onPress, active, pressed, onPointerEnter, onDragEnter, onDragOver, onDragLeave, onDrop, ...rest }: Props) {
  if (href === undefined)
    return (
      <button
        type="button"
        aria-current={active ? 'page' : undefined}
        aria-pressed={pressed}
        onClick={() => {
          closeNav()
          onPress?.()
        }}
        {...rest}
      />
    )
  const press = (event: MouseEvent) => {
    if (opensElsewhere(event)) return
    closeNav()
    if (!onPress) return
    event.preventDefault()
    onPress()
  }
  if (isOutside(href)) return <OutsideLink href={href} onClick={press} {...rest} />
  return <Link href={href} aria-current={active ? 'page' : undefined} onClick={press} {...{ onPointerEnter, onDragEnter, onDragOver, onDragLeave, onDrop }} {...rest} />
}
