import type { ReactNode } from 'react'
import { XIcon } from 'lucide-react'
import { IconButton } from '../Button'
import { cn } from '../cn'
import { useIsPhone } from '../hooks/useMediaQuery'
import { ResizablePane } from '../ResizablePane'

type Props = { label: string; title: string; strong?: boolean; closeLabel: string; onClose: () => void; children: ReactNode }

export function SidePanel({ label, title, strong = false, closeLabel, onClose, children }: Props) {
  const narrow = useIsPhone()
  return (
    <ResizablePane
      storageKey="meet-panel"
      side="right"
      defaultWidth={360}
      minWidth={280}
      maxWidth={540}
      disabled={narrow}
      className="flex flex-none flex-col rounded-md bg-sidebar max-md:absolute max-md:inset-3 max-md:bottom-22 max-md:z-10 max-md:w-auto"
      aria-label={label}
    >
      <div className={cn('flex items-center justify-between px-4 py-3 text-base', strong && 'font-medium')}>
        <span>{title}</span>
        <IconButton icon={XIcon} label={closeLabel} onClick={onClose} />
      </div>
      {children}
    </ResizablePane>
  )
}
