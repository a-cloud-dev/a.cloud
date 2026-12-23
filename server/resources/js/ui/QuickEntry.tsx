import { useState } from 'react'
import { PlusIcon } from 'lucide-react'
import { Icon } from './Icon'
import { cn } from './shadcn/utils'

export function QuickEntry({ label, onAdd, className }: { label: string; onAdd: (title: string) => void; className?: string }) {
  const [title, setTitle] = useState('')
  return (
    <form
      className={cn('flex min-h-row items-center gap-3', className)}
      onSubmit={(event) => {
        event.preventDefault()
        event.stopPropagation()
        if (title.trim() === '') return
        onAdd(title.trim())
        setTitle('')
      }}
    >
      <Icon icon={PlusIcon} size={16} className="shrink-0 text-muted-foreground" />
      <input aria-label={label} placeholder={label} value={title} enterKeyHint="enter" onChange={(event) => setTitle(event.target.value)} className="h-dense min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground" />
    </form>
  )
}
