import { useState } from 'react'
import { LinkIcon } from 'lucide-react'
import type { RichTextImage } from '../document/images'
import type { AppBlock } from '../plugins/appBlocks'
import type { DocNode } from '../model/wire'
import { Frame } from '../../Box'
import { Button } from '../../Button'
import { RowButton } from '../../kit'
import { cn } from '../../cn'
import { NameField } from '../../NameField'
import { useCreated } from '../../hooks/useCreated'
import { useFocusWhenShown } from '../../hooks/useFocusWhenShown'
import { useWhenChanged } from '../../hooks/useWhenChanged'
import { useWritten } from '../../hooks/useWritten'
import { setLink } from '../commands/marks'
import type { TextEngine } from '../engine/TextEngine'
import { createCompactEngine } from '../engine/compact'
import surface from '../surface.module.css'
import { CompactToolbar, type CompactToolbarLabels } from './CompactToolbar'
import { Suggestions, type Source } from './Suggestions'
import styles from '../richtext.module.css'

export type RichLabels = CompactToolbarLabels & { save: string; cancel: string; placeholder: string; field: string; linkPrompt: string }

type Props = {
  value: DocNode | null
  version: string | number
  labels: RichLabels
  lang: string
  readOnly?: boolean
  autoFocus?: boolean
  source?: Source
  onSave: (value: DocNode | null) => Promise<void> | void
  resetOnSave?: boolean
  media?: (src: string) => string
  titles?: { toc: string; plainCode: string }
  images?: readonly RichTextImage[]
  blocks?: readonly AppBlock[]
}

type Drawn = Pick<Props, 'media' | 'titles' | 'images' | 'blocks'>

function isBlank(doc: DocNode): boolean {
  const text = (node: DocNode): string => (node.text ?? '') + (node.content ?? []).map(text).join('')
  return text(doc).trim() === ''
}

function drawnBy({ media, titles, images = [], blocks = [] }: Drawn) {
  return { media, titles, images: () => images, blocks: () => blocks }
}

function Surface({ engine }: { engine: TextEngine }) {
  return <div ref={(element: HTMLElement | null) => engine.attach(element)} className={cn(surface.surface, styles.field, 'text-foreground')} />
}

function Reading({ value, labels, lang, onEdit, readOnly, drawn }: { value: DocNode | null; labels: RichLabels; lang: string; onEdit: () => void; readOnly: boolean; drawn: Drawn }) {
  const engine = createCompactEngine(value, { readOnly: true, label: labels.field, lang, onChange: () => undefined, ...drawnBy(drawn) })
  const empty = value === null || isBlank(value)
  if (empty) {
    return readOnly ? null : (
      <RowButton onClick={onEdit} className="min-h-16 cursor-text items-start rounded-md border border-input bg-background px-3 py-2 text-base text-subtle hover:bg-background">
        {labels.placeholder}
      </RowButton>
    )
  }
  return (
    <div onClick={readOnly ? undefined : (event) => (event.target instanceof Element && event.target.closest('a') ? undefined : onEdit())} className={cn('-mx-3 rounded-md px-3 py-1', readOnly ? 'cursor-default' : 'cursor-text hover:bg-accent')}>
      <Surface engine={engine} />
    </div>
  )
}

function useWriting(value: DocNode | null, options: Omit<Parameters<typeof createCompactEngine>[1], 'onChange'>): TextEngine {
  const [isWritten, setWritten] = useState(false)
  useWritten(isWritten)
  return useCreated(() => {
    const engine: TextEngine = createCompactEngine(value, { ...options, onChange: () => setWritten(value !== null || !isBlank(engine.model().doc)) })
    return engine
  })
}

function Editing({ value, labels, lang, source, onDone, onSave, drawn }: { value: DocNode | null; labels: RichLabels; lang: string; source?: Source; onDone: () => void; onSave: Props['onSave']; drawn: Drawn }) {
  const engine = useWriting(value, { readOnly: false, label: labels.field, lang, ...drawnBy(drawn) })
  useFocusWhenShown(engine)
  const [busy, setBusy] = useState(false)
  const [linking, setLinking] = useState(false)
  const save = async () => {
    const doc = engine.model().doc
    setBusy(true)
    try {
      await onSave(isBlank(doc) ? null : doc)
      onDone()
    } finally {
      setBusy(false)
    }
  }
  const body = (
    <div className="scroll-thin max-h-105 min-h-18 overflow-y-auto px-3 py-2">
      <Surface engine={engine} />
    </div>
  )
  const link = (href: string | null) => {
    setLinking(false)
    engine.exec(setLink(href))
    engine.focus()
  }
  const leaveLink = () => {
    setLinking(false)
    engine.focus()
  }
  return (
    <div data-typing-area className="contents">
      <Frame
        tone="selected"
        className="relative bg-background"
        onKeyDown={(event) => {
          if (event.key === 'Escape' && !event.defaultPrevented) onDone()
          if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
            event.preventDefault()
            void save()
          }
        }}
      >
        <CompactToolbar engine={engine} labels={labels} onLink={() => (engine.getToolbar().link === null ? setLinking(true) : link(null))} />
        {linking ? (
          <div className="flex border-b border-border px-2 py-1">
            <NameField icon={LinkIcon} label={labels.linkPrompt} initial="https://" selectTo={0} saveLabel={labels.save} cancelLabel={labels.cancel} onSave={link} onCancel={leaveLink} />
          </div>
        ) : null}
        {source ? <Suggestions engine={engine} source={source}>{body}</Suggestions> : body}
        <div className="flex items-center gap-2 px-2 pb-2">
          <Button variant="filled" compact onClick={() => void save()} disabled={busy}>{labels.save}</Button>
          <Button variant="text" compact onClick={onDone}>{labels.cancel}</Button>
        </div>
      </Frame>
    </div>
  )
}

export function RichField({ value, version, labels, lang, readOnly = false, autoFocus = false, source, onSave, resetOnSave = false, media, titles, images, blocks }: Props) {
  const drawn = { media, titles, images, blocks }
  const [state, setState] = useState({ editing: false, round: 0 })
  useWhenChanged(autoFocus, (on) => {
    if (on) setState((before) => (before.editing ? before : { ...before, editing: true }))
  })
  const { round } = state
  if (state.editing && !readOnly) {
    return (
      <Editing
        key={`edit-${round}`}
        value={resetOnSave ? null : value}
        labels={labels}
        lang={lang}
        source={source}
        onSave={onSave}
        drawn={drawn}
        onDone={() => {
          setState({ editing: false, round: round + 1 })
        }}
      />
    )
  }
  return <Reading key={`read-${version}-${round}`} value={value} labels={labels} lang={lang} readOnly={readOnly} drawn={drawn} onEdit={() => setState({ ...state, editing: true })} />
}
