import type { ReactNode } from 'react'

export const isOutside = (href: string) => /^(mailto:|tel:|sms:|https:\/\/)/i.test(href)

export function OutsideLink({ href, className, children }: { href: string; className?: string; children: ReactNode }) {
  return (
    <a href={href} target={href.toLowerCase().startsWith('https:') ? '_blank' : undefined} rel="noopener noreferrer" className={className}>
      {children}
    </a>
  )
}
