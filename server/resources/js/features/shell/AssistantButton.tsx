import { usePage } from '@inertiajs/react'
import { SparklesIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { setAssistantOpen, useAssistantOpen } from './assistantState'

export function AssistantButton() {
  const t = useT()
  const enabled = usePage().props.aiEnabled === true
  const open = useAssistantOpen()
  if (!enabled) return null
  return (
    <IconButton
      icon={SparklesIcon}
      label={t('shell.ai.open')}
      aria-pressed={open}
      className={open ? 'bg-accent text-primary' : 'text-primary'}
      onClick={() => setAssistantOpen(!open)}
    />
  )
}
