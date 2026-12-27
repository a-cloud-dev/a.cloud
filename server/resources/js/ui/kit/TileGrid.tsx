import type { ReactNode } from 'react'

const MIN = { narrow: 'grid-cols-[repeat(auto-fill,minmax(min(14rem,100%),1fr))]', wide: 'grid-cols-[repeat(auto-fill,minmax(min(16rem,100%),1fr))]' }

type Props = { children: ReactNode; size?: keyof typeof MIN }

export function TileGrid({ children, size = 'narrow' }: Props) {
  return <div className={`grid gap-3 ${MIN[size]}`}>{children}</div>
}
