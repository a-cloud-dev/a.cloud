import { useT } from '@/i18n'
import { richTextLabels, type RichLabels, type Source } from '@/ui/RichText'

export function useRichWording() {
  const t = useT()
  const full = richTextLabels((key) => t(`rt.${key}`))
  const field = (label: string, placeholder: string | undefined): RichLabels => ({
    toolbar: full.toolbar,
    bold: full.bold,
    italic: full.italic,
    underline: full.underline,
    strike: full.strike,
    bullets: full['slash.bullets'],
    numbers: full['slash.numbers'],
    checks: full['slash.todo'],
    heading: full['slash.h2'],
    clear: full.clear,
    undo: full.undo,
    redo: full.redo,
    link: full.link,
    linkPrompt: full['link.url'],
    save: t('common.save'),
    cancel: t('common.cancel'),
    placeholder: placeholder ?? t('plugin.rich.placeholder'),
    field: label,
  })
  const commands: Source['commandLabels'] = {
    h1: full['slash.h1'],
    h2: full['slash.h2'],
    bullets: full['slash.bullets'],
    numbers: full['slash.numbers'],
    checks: full['slash.todo'],
    bold: full.bold,
    mention: full['slash.mention'],
    issue: full['slash.issue'],
  }
  return { full, field, commands, list: full['slash.label'] }
}
