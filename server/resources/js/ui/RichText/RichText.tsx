import { useState } from 'react'
import { documentLanguage } from '../hooks/documentLanguage'
import { openInTab } from '../hooks/openTab'
import { notifyError } from '../hooks/snackbar'
import { useCreated } from '../hooks/useCreated'
import { useWhenChanged } from '../hooks/useWhenChanged'
import type { RichTextImage } from './document/images'
import { UPLOAD_TYPES } from './document/limits'
import { RichTextSession } from './document/session'
import { imageUpload, type RichTextUpload } from './document/upload'
import type { Problem } from './document/validate'
import { RichEditor } from './editor/RichEditor'
import type { PersonHit } from './editor/hits'
import type { RichTextLabels } from './labels'
import type { DocNode } from './model/wire'

export type RichTextProps = {
  value: DocNode | null
  onChange?: (value: DocNode | null) => void
  readOnly?: boolean
  mentions?: readonly PersonHit[]
  onSearchMentions?: (query: string) => void
  images?: readonly RichTextImage[]
  onUpload?: (file: File) => Promise<RichTextUpload>
  labels: RichTextLabels
}

const NO_IMAGES: readonly RichTextImage[] = []

function OpenRichText({ value, onChange, readOnly = false, mentions, onSearchMentions, images = NO_IMAGES, onUpload, labels }: RichTextProps) {
  const session = useCreated(() => new RichTextSession({ value, readOnly, labels, lang: documentLanguage(), onNavigate: openInTab }))
  const [problem, setProblem] = useState<Problem | null>(session.problem)
  useWhenChanged(value, (next) => setProblem(session.receive(next)))
  useWhenChanged(images, (next) => session.show(next))
  useWhenChanged({ onChange, labels }, (latest) => session.listen({ change: (next) => latest.onChange?.(next), refuse: (reason) => notifyError(latest.labels[reason]) }))
  if (problem !== null || session.rich === null) {
    return (
      <p role="alert" className="text-sm text-muted-foreground">
        {labels[problem ?? 'invalid']}
      </p>
    )
  }
  const feed = mentions || onSearchMentions ? { hits: mentions ?? [], onSearch: onSearchMentions } : undefined
  return <RichEditor rich={session.rich} editable={!readOnly} labels={labels} compact feed={feed} accept={UPLOAD_TYPES.join(',')} attach={onUpload ? imageUpload(onUpload, labels) : undefined} />
}

export function RichText(props: RichTextProps) {
  return <OpenRichText key={props.readOnly ? 'reading' : 'writing'} {...props} />
}
