import type { ReactNode } from 'react'
import { XIcon } from 'lucide-react'
import { IconButton } from '../Button'
import { useIsPhone } from '../hooks/useMediaQuery'
import { ResizablePane } from '../ResizablePane'

type Props = { label: string; title: string; closeLabel: string; onClose: () => void; children: ReactNode }

export function SidePanel({ label, title, closeLabel, onClose, children }: Props) {
  const phone = useIsPhone()
  return (
    <ResizablePane
      storageKey="meet-panel"
      side="right"
      defaultWidth={340}
      minWidth={280}
      maxWidth={540}
      disabled={phone}
      className="border-l border-border bg-background max-md:absolute max-md:inset-0 max-md:z-20 max-md:border-l-0"
      aria-label={label}
    >
      <div className="flex h-toolbar shrink-0 items-center justify-between border-b border-border pr-2 pl-4">
        <h2 className="truncate text-base font-semibold">{title}</h2>
        <IconButton icon={XIcon} label={closeLabel} onClick={onClose} />
      </div>
      {children}
    </ResizablePane>
  )
}
