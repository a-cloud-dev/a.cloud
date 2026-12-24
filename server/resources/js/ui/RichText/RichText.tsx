import { useState } from 'react'
import { documentLanguage } from '../hooks/documentLanguage'
import { followLink } from '../hooks/followLink'
import { notifyError } from '../hooks/snackbar'
import { useCreated } from '../hooks/useCreated'
import { useFocusWhenShown } from '../hooks/useFocusWhenShown'
import { useWhenChanged } from '../hooks/useWhenChanged'
import type { RichTextImage } from './document/images'
import { UPLOAD_TYPES } from './document/limits'
import { RichTextSession } from './document/session'
import { imageUpload, type RichTextUpload } from './document/upload'
import type { Problem } from './document/validate'
import { Fullness } from './editor/Fullness'
import { RichEditor } from './editor/RichEditor'
import type { PageHit, PersonHit } from './editor/hits'
import type { RichTextLabels } from './labels'
import type { DocNode } from './model/wire'
import type { CommentAnchor } from './plugins/anchors'
import type { AppBlock } from './plugins/appBlocks'

export type RichTextProps = {
  value: DocNode | null
  onChange?: (value: DocNode | null) => void
  readOnly?: boolean
  autoFocus?: boolean
  onCheck?: (value: DocNode | null) => void
  mentions?: readonly PersonHit[]
  onSearchMentions?: (query: string) => void
  images?: readonly RichTextImage[]
  onUpload?: (file: File) => Promise<RichTextUpload>
  passages?: readonly CommentAnchor[]
  onComment?: (quote: string, blockId: string | null) => void
  onPassage?: (id: number) => void
  searchPages?: (query: string) => Promise<readonly PageHit[]>
  blocks?: readonly AppBlock[]
  labels: RichTextLabels
}

const NO_IMAGES: readonly RichTextImage[] = []
const NO_PASSAGES: readonly CommentAnchor[] = []
const NO_BLOCKS: readonly AppBlock[] = []

type Props = RichTextProps & { session: RichTextSession; shared?: boolean }

export function SessionText({ session, shared = false, value, onChange, readOnly = false, autoFocus = false, onCheck, mentions, onSearchMentions, images = NO_IMAGES, onUpload, passages = NO_PASSAGES, onComment, onPassage, searchPages, blocks = NO_BLOCKS, labels }: Props) {
  const [received, setReceived] = useState<{ problem: Problem | null } | null>(null)
  const problem = received ? received.problem : session.problem
  useWhenChanged(value, (next) => {
    if (shared) return
    const found = session.receive(next)
    if (found !== problem) setReceived({ problem: found })
  })
  useWhenChanged(readOnly, (next) => session.rich?.engine.setReadOnly(next))
  useWhenChanged(images, (next) => session.show(next))
  useWhenChanged(blocks, (next) => session.offer(next))
  useWhenChanged(passages, (next) => session.rich?.setAnchors(next))
  useWhenChanged({ onChange, onCheck, onPassage, readOnly, labels }, (latest) => session.listen({ passage: (id) => latest.onPassage?.(id), change: (next) => (latest.readOnly ? latest.onCheck : latest.onChange)?.(next), refuse: (reason) => notifyError(latest.labels[reason]) }))
  const keyboard = useCreated(() => ({ focus: () => (autoFocus ? session.rich?.engine.focus() : undefined) }))
  useFocusWhenShown(keyboard)
  useWhenChanged(autoFocus, (on) => {
    if (on) session.rich?.engine.focus()
  })
  if (problem !== null || session.rich === null) {
    return (
      <p role="alert" className="text-sm text-muted-foreground">
        {labels[problem ?? 'invalid']}
      </p>
    )
  }
  const feed = mentions || onSearchMentions ? { hits: mentions ?? [], onSearch: onSearchMentions } : undefined
  return <RichEditor rich={session.rich} editable={!readOnly} notice={readOnly ? undefined : <Fullness session={session} labels={labels} />} labels={labels} compact feed={feed} blocks={blocks} onComment={onComment} sources={searchPages ? { pages: searchPages } : undefined} accept={UPLOAD_TYPES.join(',')} attach={onUpload ? imageUpload(onUpload, labels) : undefined} />
}

function OpenRichText(props: RichTextProps) {
  const { value, readOnly = false, onCheck, labels } = props
  const session = useCreated(() => new RichTextSession({ value, readOnly, tickable: onCheck !== undefined, labels, lang: documentLanguage(), onNavigate: followLink }))
  return <SessionText {...props} session={session} />
}

export function RichText(props: RichTextProps) {
  return <OpenRichText key={props.readOnly ? (props.onCheck ? 'ticking' : 'reading') : 'writing'} {...props} />
}
