import type { ComponentProps } from 'react'
import { targetOf } from './hooks/outside'

type Props = Omit<ComponentProps<'a'>, 'target' | 'rel' | 'href'> & { href: string }

export function OutsideLink({ href, children, ...rest }: Props) {
  return (
    <a href={href} target={targetOf(href)} rel="noopener noreferrer" {...rest}>
      {children}
    </a>
  )
}
