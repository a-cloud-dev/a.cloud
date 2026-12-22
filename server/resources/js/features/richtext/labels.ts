import { useT } from '@/i18n'
import { richTextLabels, type RichTextLabels } from '@/ui/RichText'

export function useRichTextLabels(): RichTextLabels {
  const t = useT()
  return richTextLabels((key) => t(`rt.${key}`))
}
