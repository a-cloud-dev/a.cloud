import type { LucideIcon } from '@/ui/Icon'
import type { MessageKey, Translator } from '@/i18n'
import { createOffice, officeTemplates } from '@/features/office/light'

type Context = { t: Translator }

export type Creation = { id: string; label: MessageKey; icon: LucideIcon; run: (context: Context) => void }

export const creations: readonly Creation[] = officeTemplates.map((template) => ({
  id: template.id,
  label: template.label,
  icon: template.icon,
  run: ({ t }: Context) => createOffice(template, t),
}))
