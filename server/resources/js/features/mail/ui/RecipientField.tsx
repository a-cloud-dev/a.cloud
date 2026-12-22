import { useRef, useState } from 'react'
import type { MailSuggestion } from '@/types/api'
import { ChipInput } from '@/ui/ChipInput'
import { mailApi } from '../data/mailApi'
import { useMailT } from '../messages'
import { personText } from '../model/compose'

type Props = { label: string; value: string; onChange: (value: string) => void; onExtra?: (() => void) | null }

export function RecipientField({ label, value, onChange, onExtra = null }: Props) {
  const t = useMailT()
  const asked = useRef('')
  const [found, setFound] = useState<MailSuggestion[]>([])
  const look = async (query: string) => {
    asked.current = query
    const items = query === '' ? [] : await mailApi.suggest(query).catch(() => [])
    if (asked.current === query) setFound(items)
  }
  return (
    <ChipInput
      label={label}
      value={value}
      onChange={onChange}
      suggestions={found.map((item) => ({ id: item.address, label: item.name || item.address, detail: item.name ? item.address : undefined, insert: personText({ name: item.name, address: item.address }) }))}
      suggestionsLabel={t('mail.suggestions')}
      onQuery={(query) => void look(query)}
      action={onExtra ? { label: t('mail.ccBcc'), onSelect: onExtra } : null}
    />
  )
}
