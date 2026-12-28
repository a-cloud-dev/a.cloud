import { useEffect, useSyncExternalStore } from 'react'
import { tNow, useT } from '@/i18n'
import { documentLanguage } from '../dom/documentLanguage'
import { followLink } from '../dom/followLink'
import { notifyError } from '../dom/snackbar'
import { useCreated } from '../hooks/useCreated'
import type { RichTextImage } from './document/images'
import { UPLOAD_TYPES } from './document/limits'
import { RichTextSession } from './document/session'
import { imageUpload, type RichTextUpload } from './document/upload'
import { Fullness } from './editor/Fullness'
import { RichEditor } from './editor/RichEditor'
import type { PageHit, PersonHit } from './editor/hits'
import type { DocNode } from './model/wire'
import type { Room } from './ToolsFrame'
import type { CommentAnchor } from './plugins/anchors'
import type { AppBlock } from './plugins/appBlocks'

export type RichTextProps = Room & {
  value: DocNode | null
  onChange?: (value: DocNode | null) => void
  label?: string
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
}

const NO_IMAGES: readonly RichTextImage[] = []
const NO_PASSAGES: readonly CommentAnchor[] = []
const NO_BLOCKS: readonly AppBlock[] = []

type Props = RichTextProps & { session: RichTextSession; shared?: boolean }

export function SessionText({ session, shared = false, label, value, onChange, readOnly = false, autoFocus = false, onCheck, mentions, onSearchMentions, images = NO_IMAGES, onUpload, passages = NO_PASSAGES, onComment, onPassage, searchPages, blocks = NO_BLOCKS, fills, tools }: Props) {
  const t = useT()
  const problem = useSyncExternalStore(session.watch, session.found, session.found)
  useEffect(() => {
    if (!shared) session.receive(value)
  }, [session, shared, value])
  useEffect(() => session.rich?.engine.setReadOnly(readOnly), [session, readOnly])
  useEffect(() => session.rich?.engine.setLabel(label ?? t('rt.editor')), [session, label, t])
  useEffect(() => session.show(images), [session, images])
  useEffect(() => session.offer(blocks), [session, blocks])
  useEffect(() => session.rich?.setAnchors(passages), [session, passages])
  useEffect(() => {
    session.listen({ passage: (id) => onPassage?.(id), change: (next) => (readOnly ? onCheck : onChange)?.(next), refuse: (reason) => notifyError(tNow(`rt.${reason}`)) })
  }, [session, onChange, onCheck, onPassage, readOnly])
  useEffect(() => {
    if (autoFocus) session.rich?.engine.begin()
  }, [session, autoFocus])
  if (problem !== null || session.rich === null) {
    return (
      <p role="alert" className="text-sm text-muted-foreground">
        {t(`rt.${problem ?? 'invalid'}`)}
      </p>
    )
  }
  const feed = mentions || onSearchMentions ? { hits: mentions ?? [], onSearch: onSearchMentions } : undefined
  return <RichEditor fills={fills} tools={tools} rich={session.rich} editable={!readOnly} notice={readOnly ? undefined : <Fullness session={session} />} compact feed={feed} blocks={blocks} onComment={onComment} sources={searchPages ? { pages: searchPages } : undefined} accept={UPLOAD_TYPES.join(',')} attach={onUpload ? imageUpload(onUpload) : undefined} />
}

function OpenRichText(props: RichTextProps) {
  const { value, readOnly = false, onCheck } = props
  const session = useCreated(() => new RichTextSession({ value, readOnly, tickable: onCheck !== undefined, lang: documentLanguage(), onNavigate: followLink }))
  return <SessionText {...props} session={session} />
}

export function RichText(props: RichTextProps) {
  return <OpenRichText key={props.readOnly ? (props.onCheck ? 'ticking' : 'reading') : 'writing'} {...props} />
}
