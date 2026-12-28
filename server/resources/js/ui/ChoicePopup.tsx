import { useState, type ReactElement, type ReactNode } from 'react'
import { CheckIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { useIsPhone } from './hooks/useMediaQuery'
import { plain } from './plain'
import { Popover } from './Popover'
import { Command, CommandEmpty, CommandInput, CommandItem, CommandList } from './shadcn/command'

type Choice = { value: string; text: string; label: ReactNode }

type Props = { label: string; trigger: ReactElement; value: string; choices: readonly Choice[]; onChoose: (value: string) => void }

export function ChoicePopup({ label, trigger, value, choices, onChoose }: Props) {
  const t = useT()
  const phone = useIsPhone()
  const [open, setOpen] = useState(false)
  const [query, setQuery] = useState('')
  const wanted = plain(query.trim())
  const change = (next: boolean) => {
    setOpen(next)
    setQuery('')
  }
  return (
    <Popover trigger={trigger} open={open} onOpenChange={change} label={label} size="narrow" padding="none" focus={phone ? 'panel' : 'move'}>
      <Command shouldFilter={false} label={label} defaultValue={value}>
        <CommandInput placeholder={t('plugin.choices.find')} aria-label={t('plugin.choices.find')} value={query} onValueChange={setQuery} />
        <CommandList>
          <CommandEmpty>{t('plugin.choices.none')}</CommandEmpty>
          {choices
            .filter((choice) => plain(choice.text).includes(wanted))
            .map((choice) => (
              <CommandItem
                key={choice.value}
                value={choice.value}
                onSelect={() => {
                  change(false)
                  onChoose(choice.value)
                }}
              >
                <span className="flex min-w-0 flex-1 items-center gap-2 truncate">{choice.label}</span>
                {choice.value === value ? <CheckIcon className="shrink-0" /> : null}
              </CommandItem>
            ))}
        </CommandList>
      </Command>
    </Popover>
  )
}
