import type { ReactNode } from 'react'

const MIN = { small: 'grid-cols-[repeat(auto-fill,minmax(min(10rem,100%),1fr))]', narrow: 'grid-cols-[repeat(auto-fill,minmax(min(14rem,100%),1fr))]', wide: 'grid-cols-[repeat(auto-fill,minmax(min(16rem,100%),1fr))]' }

type Props = { children: ReactNode; size?: keyof typeof MIN; list?: boolean; label?: string }

export function TileGrid({ children, size = 'narrow', list = false, label }: Props) {
  const Holder = list ? 'ul' : 'div'
  return (
    <Holder aria-label={label} className={`grid gap-3 ${MIN[size]}`}>
      {children}
    </Holder>
  )
}
