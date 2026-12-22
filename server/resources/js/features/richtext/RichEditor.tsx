import type { ComponentProps } from 'react'
import { RichEditor as Editor } from '@/ui/RichText'
import { useRichTextLabels } from './labels'
import { SOURCES } from './sources'

type Props = Pick<ComponentProps<typeof Editor>, 'rich' | 'editable' | 'onComment' | 'attach'>

export function RichEditor(props: Props) {
  const labels = useRichTextLabels()
  return <Editor {...props} labels={labels} sources={SOURCES} />
}
