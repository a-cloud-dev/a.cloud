import { useState, useSyncExternalStore } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { uploadForPlugin } from '@/http/pluginCall'
import { documentLanguage } from '@/ui/hooks/documentLanguage'
import { useCreated } from '@/ui/hooks/useCreated'
import { RichField, RichText, type PersonHit, type RichTextImage } from '@/ui/RichText'
import { embeddedOnly } from '@/ui/RichText/document/images'
import { validateDocument } from '@/ui/RichText/document/validate'
import { useDraft } from './draft.ts'
import { useRichWording } from './richLabels.ts'
import { fileAddress, type Session } from './session.ts'
import { createSearch } from './suggestions.ts'

type Props = { session: Session; id: number; props: PropsOf<'RichText'>; events: readonly string[] }

function storedImages(files: Record<string, string> | undefined, props: Props['props']): RichTextImage[] {
  return (props.images ?? []).flatMap(({ src, file }) => {
    const url = fileAddress(files, file)
    return url ? [{ src, url }] : []
  })
}

function LiveText({ session, id, props, events }: Props) {
  const { full } = useRichWording()
  const writes = events.includes('change') && !props.readOnly
  const [value, change] = useDraft(session, id, props.value, writes)
  const [added, setAdded] = useState<readonly RichTextImage[]>([])
  const [people, setPeople] = useState<readonly PersonHit[]>([])
  const search = useCreated(() => createSearch(session, id))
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
  return (
    <RichText
      labels={full}
      value={value}
      onChange={change}
      readOnly={!writes}
      autoFocus={props.autoFocus}
      onCheck={props.readOnly && events.includes('check') ? (next) => session.emit(id, 'check', next) : undefined}
      images={[...added.filter((image) => !stored.some(({ src }) => src === image.src)), ...stored]}
      mentions={events.includes('search') ? people : undefined}
      onSearchMentions={events.includes('search') ? (query) => void mention(query) : undefined}
      onUpload={events.includes('upload') ? upload : undefined}
    />
  )
}

function SavedText({ session, id, props, events }: Props) {
  const files = useSyncExternalStore(session.subscribe, session.pageFiles)
  const wording = useRichWording()
  const [value, save] = useDraft(session, id, props.value, true, 'save')
  const search = useCreated(() => createSearch(session, id))
  if (value !== null && !validateDocument(value).ok) {
    return (
      <p role="alert" className="text-sm text-muted-foreground">
        {wording.full.invalid}
      </p>
    )
  }
  const source = events.includes('search')
    ? {
        list: wording.list,
        commandLabels: wording.commands,
        people: async (query: string) => (await search('mention', query)).map((hit) => ({ id: `u${hit.id}`, label: hit.label, text: hit.text })),
        issues: async (query: string) => (await search('issue', query)).map((hit) => ({ id: `i${hit.id}`, label: hit.label, text: hit.text })),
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
    />
  )
}

export default function RemoteRichText(props: Props) {
  const writable = !props.props.readOnly
  return writable && !props.events.includes('change') && props.events.includes('save') ? <SavedText {...props} /> : <LiveText {...props} />
}
