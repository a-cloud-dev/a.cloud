import { lazy, Suspense, use, useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { uploadForPlugin } from '@/http/pluginCall'
import { documentLanguage } from '@/ui/dom/documentLanguage'
import { useCreated } from '@/ui/hooks/useCreated'
import { ReadingText, RichField, RichInput, RichText, type PersonHit, type RichTextImage, type Source } from '@/ui/RichText'
import { embeddedOnly } from '@/ui/RichText/document/images'
import { validateDocument } from '@/ui/RichText/document/validate'
import type { AppBlock } from '@/ui/RichText/plugins/appBlocks'
import { useDraft } from './draft.ts'
import { same } from './held.ts'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress, type Session } from './session.ts'
import { createPageSearch, createSearch } from './suggestions.ts'
import { WindowBody } from './windowRoom.ts'

const SharedText = lazy(() => import('./collab.tsx'))

type Props = PartProps<'RichText'>
type Rich = PropsOf<'RichText'>

function storedImages(files: Record<string, string> | undefined, props: Rich): RichTextImage[] {
  return (props.images ?? []).flatMap(({ src, file }) => {
    const url = fileAddress(files, file)
    return url ? [{ src, url }] : []
  })
}

function blocksOf(session: Session, props: Rich): AppBlock[] {
  return (props.blocks ?? []).map(({ links, doc, ...block }) => ({
    ...block,
    doc: doc ?? null,
    links: (links ?? []).flatMap(({ title, to, note }) => {
      const href = session.link(to)
      return href === null ? [] : [{ title, href, note }]
    }),
  }))
}

function useRoom({ id, props }: Props['node']) {
  const body = use(WindowBody)
  const fills = body.text === id
  const below = props.tools === 'below'
  return { fills, tools: below ? ((fills ? body.tools : undefined) ?? 'below') : 'above' } as const
}

function usePageLinks(session: Session, id: number, events: readonly string[]) {
  const ask = useCreated(() => createPageSearch(session, id))
  if (!events.includes('pagesearch')) return undefined
  return async (query: string) =>
    (await ask(query)).flatMap(({ title, to }) => {
      const href = session.link(to)
      return href === null ? [] : [{ href, title }]
    })
}

function LiveText({ session, node }: Props) {
  const { id, props, events } = node
  const on = sends(session, node)
  const writes = events.includes('change') && !props.readOnly
  const [value, change] = useDraft(session, id, props.value, writes, 'change', 'typed')
  const [added, setAdded] = useState<readonly RichTextImage[]>([])
  const [people, setPeople] = useState<readonly PersonHit[]>([])
  const search = useCreated(() => createSearch(session, id))
  const pages = usePageLinks(session, id, events)
  const files = usePageFiles(session)
  const stored = storedImages(files, props)
  const room = useRoom(node)
  const upload = async (file: File) => {
    const staged = await uploadForPlugin(session.plugin.id, file, () => undefined)
    const src = `upload:${staged}`
    setAdded((current) => [...current, { src, url: URL.createObjectURL(file) }])
    session.emit(id, 'upload', { id: staged, name: file.name, size: file.size })
    return { src, name: file.name }
  }
  const mention = async (query: string) => setPeople((await search('mention', query)).map((hit) => ({ id: hit.id, name: hit.label })))
  const shared = {
    ...room,
    label: props.label,
    autoFocus: props.autoFocus,
    images: [...added.filter((image) => !stored.some(({ src }) => src === image.src)), ...stored],
    mentions: events.includes('search') ? people : undefined,
    blocks: blocksOf(session, props),
    onSearchMentions: events.includes('search') ? (query: string) => void mention(query) : undefined,
    onUpload: events.includes('upload') ? upload : undefined,
    passages: props.passages?.map(({ id: passage, quote, block, active }) => ({ id: passage, quote, blockId: block ?? null, active: active === true })),
    onComment: on('comment', (quote: string, block: string | null) => ({ quote, block })),
    onPassage: on('passage', (passage: number) => passage),
    searchPages: pages ? async (query: string) => (await pages(query)).map(({ href, title }) => ({ id: href, href, title, emoji: '', detail: '' })) : undefined,
  }
  if (props.session) {
    return (
      <Suspense fallback={<RichText {...shared} value={props.value} readOnly />}>
        <SharedText {...shared} session={session} node={node} readOnly={props.readOnly} />
      </Suspense>
    )
  }
  const Text = props.readOnly && props.contents ? ReadingText : RichText
  return <Text {...shared} value={value} onChange={change} readOnly={!writes} onCheck={props.readOnly && events.includes('check') ? (next) => session.emit(id, 'check', next) : undefined} />
}

function useSource(session: Session, id: number, events: readonly string[]): Source | undefined {
  const search = useCreated(() => createSearch(session, id))
  const pages = usePageLinks(session, id, events)
  const people = events.includes('search')
  if (!people && !pages) return undefined
  return {
    people: async (query) => (people ? (await search('mention', query)).map((hit) => ({ id: `u${hit.id}`, label: hit.label, text: hit.text, userId: hit.id })) : []),
    issues: async (query) => (people ? (await search('issue', query)).map((hit) => ({ id: `i${hit.id}`, label: hit.label, text: hit.text })) : []),
    pages: pages ? async (query) => (await pages(query)).map(({ href, title }) => ({ id: href, label: title, text: '', href })) : undefined,
  }
}

function Unknown() {
  const t = useT()
  return (
    <p role="alert" className="text-sm text-muted-foreground">
      {t('rt.invalid')}
    </p>
  )
}

function SavedText({ session, node }: Props) {
  const { id, props, events } = node
  const files = usePageFiles(session)
  const [value, save] = useDraft(session, id, props.value, true, 'save', 'committed')
  const source = useSource(session, id, events)
  if (value !== null && !validateDocument(value).ok) return <Unknown />
  return (
    <RichField
      value={value}
      version={JSON.stringify(value)}
      label={props.label}
      placeholder={props.placeholder}
      lang={documentLanguage()}
      source={source}
      onSave={save}
      autoFocus={props.autoFocus}
      media={embeddedOnly}
      images={storedImages(files, props)}
      blocks={blocksOf(session, props)}
    />
  )
}

function FieldText({ session, node }: Props) {
  const { id, props, events } = node
  const source = useSource(session, id, events)
  const room = useRoom(node)
  const [value, change] = useDraft(session, id, props.value, true, 'change', 'typed')
  const [held, setHeld] = useState({ value, round: 0 })
  if (!same(held.value, value)) setHeld({ value, round: held.round + 1 })
  const write = (next: typeof value) => {
    setHeld((before) => ({ ...before, value: next }))
    change(next)
  }
  if (value !== null && !validateDocument(value).ok) return <Unknown />
  return <RichInput {...room} quiet={props.tools === 'marked'} key={held.round} source={source} media={embeddedOnly} value={value} label={props.label} placeholder={props.placeholder} lang={documentLanguage()} autoFocus={props.autoFocus} onChange={write} />
}

export default function RemoteRichText(props: Props) {
  const { props: given, events } = props.node
  if (given.variant === 'field' && !given.readOnly && events.includes('change')) return <FieldText {...props} />
  return !given.readOnly && !given.session && !events.includes('change') && events.includes('save') ? <SavedText {...props} /> : <LiveText {...props} />
}
