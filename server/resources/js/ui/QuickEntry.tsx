import { useState, type KeyboardEvent } from 'react'
import { PlusIcon } from 'lucide-react'
import { Icon } from './Icon'
import { isPlainEnter } from './hooks/plainEnter'
import { useWritten } from './hooks/useWritten'
import { cn } from './shadcn/utils'

export function QuickEntry({ label, onAdd, className }: { label: string; onAdd: (title: string) => void; className?: string }) {
  const [title, setTitle] = useState('')
  useWritten(title.trim() !== '')
  const enter = (event: KeyboardEvent<HTMLInputElement>) => {
    if (!isPlainEnter(event)) return
    event.preventDefault()
    if (title.trim() === '') return
    onAdd(title.trim())
    setTitle('')
  }
  return (
    <div className={cn('flex min-h-row items-center gap-3', className)}>
      <Icon icon={PlusIcon} size={16} className="shrink-0 text-muted-foreground" />
      <input aria-label={label} placeholder={label} value={title} enterKeyHint="enter" onChange={(event) => setTitle(event.target.value)} onKeyDown={enter} className="h-dense min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground" />
    </div>
  )
}
