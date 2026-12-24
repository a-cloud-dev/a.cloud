import { lazy, Suspense, useState, useSyncExternalStore } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { uploadForPlugin } from '@/http/pluginCall'
import { documentLanguage } from '@/ui/hooks/documentLanguage'
import { useCreated } from '@/ui/hooks/useCreated'
import { RichField, RichText, type PersonHit, type RichTextImage } from '@/ui/RichText'
import { embeddedOnly } from '@/ui/RichText/document/images'
import { validateDocument } from '@/ui/RichText/document/validate'
import type { AppBlock } from '@/ui/RichText/plugins/appBlocks'
import { useDraft } from './draft.ts'
import { useRichWording } from './richLabels.ts'
import { fileAddress, type Session } from './session.ts'
import { createPageSearch, createSearch } from './suggestions.ts'

const SharedText = lazy(() => import('./collab.tsx'))

type Props = { session: Session; id: number; props: PropsOf<'RichText'>; events: readonly string[] }

function storedImages(files: Record<string, string> | undefined, props: Props['props']): RichTextImage[] {
  return (props.images ?? []).flatMap(({ src, file }) => {
    const url = fileAddress(files, file)
    return url ? [{ src, url }] : []
  })
}

function blocksOf(session: Session, props: Props['props']): AppBlock[] {
  return (props.blocks ?? []).map(({ links, doc, ...block }) => ({
    ...block,
    doc: doc ?? null,
    links: (links ?? []).flatMap(({ title, to, note }) => {
      const href = session.link(to)
      return href === null ? [] : [{ title, href, note }]
    }),
  }))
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

function LiveText({ session, id, props, events }: Props) {
  const { full } = useRichWording()
  const writes = events.includes('change') && !props.readOnly
  const [value, change] = useDraft(session, id, props.value, writes, 'change', 'typed')
  const [added, setAdded] = useState<readonly RichTextImage[]>([])
  const [people, setPeople] = useState<readonly PersonHit[]>([])
  const search = useCreated(() => createSearch(session, id))
  const pages = usePageLinks(session, id, events)
  const files = useSyncExternalStore(session.subscribe, session.pageFiles)
  const stored = storedImages(files, props)
  const upload = async (file: File) => {
    const staged = await uploadForPlugin(session.plugin.id, file, () => undefined)
    const src = `upload:${staged}`
    setAdded((current) => [...current, { src, url: URL.createObjectURL(file) }])
    session.emit(id, 'upload', { id: staged, name: file.name, size: file.size })
    return { src, name: file.name }
  }
  const mention = async (query: string) => setPeople((await search('mention', query)).map((hit) => ({ id: hit.id, name: hit.label })))
  const shared = {
    labels: full,
    autoFocus: props.autoFocus,
    images: [...added.filter((image) => !stored.some(({ src }) => src === image.src)), ...stored],
    mentions: events.includes('search') ? people : undefined,
    blocks: blocksOf(session, props),
    onSearchMentions: events.includes('search') ? (query: string) => void mention(query) : undefined,
    onUpload: events.includes('upload') ? upload : undefined,
    passages: props.passages?.map(({ id: passage, quote, block, active }) => ({ id: passage, quote, blockId: block ?? null, active: active === true })),
    onComment: events.includes('comment') ? (quote: string, block: string | null) => void session.emit(id, 'comment', { quote, block }) : undefined,
    onPassage: events.includes('passage') ? (passage: number) => void session.emit(id, 'passage', passage) : undefined,
    searchPages: pages ? async (query: string) => (await pages(query)).map(({ href, title }) => ({ id: href, href, title, emoji: '', detail: '' })) : undefined,
  }
  if (props.session) {
    return (
      <Suspense fallback={<RichText {...shared} value={props.value} readOnly />}>
        <SharedText {...shared} session={session} id={id} node={props} events={events} readOnly={props.readOnly} />
      </Suspense>
    )
  }
  return <RichText {...shared} value={value} onChange={change} readOnly={!writes} onCheck={props.readOnly && events.includes('check') ? (next) => session.emit(id, 'check', next) : undefined} />
}

function SavedText({ session, id, props, events }: Props) {
  const files = useSyncExternalStore(session.subscribe, session.pageFiles)
  const wording = useRichWording()
  const [value, save] = useDraft(session, id, props.value, true, 'save', 'committed')
  const search = useCreated(() => createSearch(session, id))
  const pages = usePageLinks(session, id, events)
  if (value !== null && !validateDocument(value).ok) {
    return (
      <p role="alert" className="text-sm text-muted-foreground">
        {wording.full.invalid}
      </p>
    )
  }
  const people = events.includes('search')
  const source =
    people || pages
      ? {
          list: wording.list,
          commandLabels: wording.commands,
          people: async (query: string) => (people ? (await search('mention', query)).map((hit) => ({ id: `u${hit.id}`, label: hit.label, text: hit.text, userId: hit.id })) : []),
          issues: async (query: string) => (people ? (await search('issue', query)).map((hit) => ({ id: `i${hit.id}`, label: hit.label, text: hit.text })) : []),
          pages: pages ? async (query: string) => (await pages(query)).map(({ href, title }) => ({ id: href, label: title, text: '', href })) : undefined,
        }
      : undefined
  return (
    <RichField
      value={value}
      version={JSON.stringify(value)}
      labels={wording.field(props.label, props.placeholder)}
      lang={documentLanguage()}
      source={source}
      onSave={save}
      autoFocus={props.autoFocus}
      media={embeddedOnly}
      titles={{ toc: wording.full.toc, plainCode: wording.full['code.plain'] }}
      images={storedImages(files, props)}
      blocks={blocksOf(session, props)}
    />
  )
}

export default function RemoteRichText(props: Props) {
  const writable = !props.props.readOnly
  return writable && !props.props.session && !props.events.includes('change') && props.events.includes('save') ? <SavedText {...props} /> : <LiveText {...props} />
}
