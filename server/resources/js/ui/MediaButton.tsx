import type { ReactNode } from 'react'

type Props = { label: string; onClick: () => void; children: ReactNode }

export function MediaButton({ label, onClick, children }: Props) {
  return (
    <button type="button" data-slot="media-button" aria-label={label} onClick={onClick} className="block w-fit max-w-full shrink-0 cursor-pointer overflow-hidden rounded-md outline-none hover:opacity-90 focus-visible:ring-2 focus-visible:ring-ring/40">
      {children}
    </button>
  )
}
