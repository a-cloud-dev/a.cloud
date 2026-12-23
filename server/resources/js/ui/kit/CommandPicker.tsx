import { useRef, useState, type ReactNode } from 'react'
import { Command as CommandPrimitive } from 'cmdk'
import { Popover } from '../Popover'
import { CommandEmpty, CommandItem, CommandList } from '../shadcn/command'
import { cn } from '../shadcn/utils'

export type CommandOption = { id: string; label: string }

type Props = {
  options: readonly CommandOption[]
  label: string
  placeholder: string
  emptyText: string
  icon?: ReactNode
  onPick: (id: string) => void
}

const matches = (_value: string, search: string, keywords?: string[]) => (keywords?.join(' ').toLowerCase().includes(search.trim().toLowerCase()) ? 1 : 0)

export function CommandPicker({ options, label, placeholder, emptyText, icon, onPick }: Props) {
  const [open, setOpen] = useState(false)
  const [search, setSearch] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const finish = () => {
    setOpen(false)
    setSearch('')
    input.current?.blur()
  }
  return (
    <CommandPrimitive filter={matches} loop className="w-25 flex-none transition-[width] duration-150 focus-within:w-60">
      <Popover
        focus="keep"
        open={open}
        size="menu"
        padding="none"
        label={label}
        anchor={
          <div className="flex h-dense items-center gap-1 rounded-md bg-background px-2 text-sm">
            {icon}
            <CommandPrimitive.Input
              ref={input}
              aria-label={label}
              placeholder={placeholder}
              value={search}
              onValueChange={setSearch}
              onFocus={() => setOpen(true)}
              onBlur={() => setOpen(false)}
              onKeyDown={(event) => {
                if (event.key === 'Escape') finish()
              }}
              className={cn('h-full w-full min-w-0 bg-transparent outline-none placeholder:text-foreground')}
            />
          </div>
        }
      >
        <div onMouseDown={(event) => event.preventDefault()}>
          <CommandList>
            <CommandEmpty>{emptyText}</CommandEmpty>
            {options.map((option) => (
              <CommandItem key={option.id} value={option.id} keywords={[option.label]} onSelect={() => { onPick(option.id); finish() }}>
                {option.label}
              </CommandItem>
            ))}
          </CommandList>
        </div>
      </Popover>
    </CommandPrimitive>
  )
}
