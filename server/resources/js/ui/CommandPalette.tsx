import type { ReactNode, ReactElement } from 'react'
import { IconButton } from './Button'
import { glyph, type LucideIcon } from './Icon'
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from './shadcn/command'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from './shadcn/dialog'
import { useReturnFocus } from './hooks/useReturnFocus'

export type PaletteAction = { id: string; label: string; icon: LucideIcon; onSelect: () => void }
export type PaletteItem = { id: string; label: string; hint?: string; icon?: LucideIcon | ReactElement; keywords?: string[]; actions?: readonly PaletteAction[]; onSelect: () => void }
export type PaletteGroup = { id: string; heading: string; items: readonly PaletteItem[] }

type Props = {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  placeholder: string
  empty: string
  query: string
  onQueryChange: (query: string) => void
  groups: readonly PaletteGroup[]
  busy?: boolean
  footer?: ReactNode
  closeOnPick?: boolean
}

export function CommandPalette({ open, onOpenChange, title, placeholder, empty, query, onQueryChange, groups, busy, footer, closeOnPick = true }: Props) {
  const focus = useReturnFocus()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="top-24 translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-xl" aria-describedby={undefined} onOpenAutoFocus={focus.remember} onCloseAutoFocus={focus.restore}>
        <DialogTitle className="sr-only">{title}</DialogTitle>
        <DialogDescription className="sr-only">{placeholder}</DialogDescription>
        <Command label={title} shouldFilter={false} loop>
          <CommandInput value={query} onValueChange={onQueryChange} placeholder={placeholder} aria-busy={busy} />
          <CommandList>
            {busy ? null : <CommandEmpty>{empty}</CommandEmpty>}
            {groups.map((group) => (
              <CommandGroup key={group.id} heading={group.heading}>
                {group.items.map((item) => (
                  <CommandItem
                    key={item.id}
                    value={`${group.id}:${item.id}`}
                    keywords={item.keywords}
                    onSelect={() => {
                      if (closeOnPick) onOpenChange(false)
                      item.onSelect()
                    }}
                  >
                    {item.icon ? glyph(item.icon, 16) : null}
                    <span className="min-w-0 flex-1 truncate">{item.label}</span>
                    {item.hint ? <span className="shrink-0 truncate text-xs text-muted-foreground">{item.hint}</span> : null}
                    {item.actions && item.actions.length > 0 ? (
                      <span
                        className="flex shrink-0 items-center gap-0.5"
                        onClick={(event) => event.stopPropagation()}
                        onMouseDown={(event) => event.stopPropagation()}
                      >
                        {item.actions.map((action) => (
                          <IconButton
                            key={action.id}
                            icon={action.icon}
                            label={action.label}
                            small
                            onClick={() => {
                              onOpenChange(false)
                              action.onSelect()
                            }}
                          />
                        ))}
                      </span>
                    ) : null}
                  </CommandItem>
                ))}
              </CommandGroup>
            ))}
          </CommandList>
        </Command>
        {footer}
      </DialogContent>
    </Dialog>
  )
}
