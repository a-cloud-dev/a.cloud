import type { ComponentProps } from 'react'
import { targetOf } from './hooks/outside'

export const isOutside = (href: string) => /^(mailto:|tel:|sms:|https:\/\/)/i.test(href)

type Props = Omit<ComponentProps<'a'>, 'target' | 'rel' | 'href'> & { href: string }

export function OutsideLink({ href, children, ...rest }: Props) {
  return (
    <a href={href} target={targetOf(href)} rel="noopener noreferrer" {...rest}>
      {children}
    </a>
  )
}
