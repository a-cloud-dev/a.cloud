import { useEffect, useState } from 'react'
import { LinkIcon } from 'lucide-react'
import { useT } from '@/i18n'
import type { RichTextImage } from '../document/images'
import type { AppBlock } from '../plugins/appBlocks'
import type { DocNode } from '../model/wire'
import { TriggerStore } from '../plugins/trigger'
import { Frame } from '../../Box'
import { Button } from '../../Button'
import { RowButton } from '../../kit'
import { cn } from '../../cn'
import { NameField } from '../../NameField'
import { useCreated } from '../../hooks/useCreated'
import { useWritten } from '../../hooks/useWritten'
import { setLink } from '../commands/marks'
import type { TextEngine } from '../engine/TextEngine'
import { createCompactEngine } from '../engine/compact'
import { Surface } from '../engine/Surface'
import surface from '../surface.module.css'
import { CompactToolbar } from './CompactToolbar'
import { Suggestions, type Source } from './Suggestions'
import styles from '../richtext.module.css'

type Props = {
  value: DocNode | null
  version: string | number
  label: string
  placeholder?: string
  lang: string
  readOnly?: boolean
  autoFocus?: boolean
  source?: Source
  onSave: (value: DocNode | null) => Promise<void> | void
  resetOnSave?: boolean
  media?: (src: string) => string
  images?: readonly RichTextImage[]
  blocks?: readonly AppBlock[]
}

type Drawn = Pick<Props, 'media' | 'images' | 'blocks'>

function isBlank(doc: DocNode): boolean {
  const text = (node: DocNode): string => (node.text ?? '') + (node.content ?? []).map(text).join('')
  return text(doc).trim() === ''
}

function drawnBy({ media, images = [], blocks = [] }: Drawn) {
  return { media, images: () => images, blocks: () => blocks }
}

const SURFACE = cn(surface.surface, styles.field, 'text-foreground')

function Reading({ value, label, placeholder, lang, onEdit, readOnly, drawn }: { value: DocNode | null; label: string; placeholder?: string; lang: string; onEdit: () => void; readOnly: boolean; drawn: Drawn }) {
  const t = useT()
  const engine = createCompactEngine(value, { readOnly: true, label, lang, onChange: () => undefined, ...drawnBy(drawn) })
  const empty = value === null || isBlank(value)
  if (empty) {
    return readOnly ? null : (
      <RowButton onClick={onEdit} className="min-h-16 cursor-text items-start rounded-md border border-input bg-background px-3 py-2 text-base text-subtle hover:bg-background">
        {placeholder ?? t('plugin.rich.placeholder')}
      </RowButton>
    )
  }
  return (
    <div onClick={readOnly ? undefined : (event) => (event.target instanceof Element && event.target.closest('a') ? undefined : onEdit())} className={cn('-mx-3 rounded-md px-3 py-1', readOnly ? 'cursor-default' : 'cursor-text hover:bg-accent')}>
      <Surface engine={engine} className={SURFACE} />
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

function Editing({ value, label, lang, source, onDone, onSave, drawn }: { value: DocNode | null; label: string; lang: string; source?: Source; onDone: () => void; onSave: Props['onSave']; drawn: Drawn }) {
  const t = useT()
  const triggers = useCreated(() => new TriggerStore())
  const engine = useWriting(value, { readOnly: false, label, lang, triggers, ...drawnBy(drawn) })
  useEffect(() => engine.focus(), [engine])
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
        <CompactToolbar engine={engine} onLink={() => (engine.getToolbar().link === null ? setLinking(true) : link(null))} />
        {linking ? (
          <div className="flex border-b border-border px-2 py-1">
            <NameField icon={LinkIcon} label={t('rt.link.url')} initial="https://" selectTo={0} saveLabel={t('common.save')} cancelLabel={t('common.cancel')} onSave={link} onCancel={leaveLink} />
          </div>
        ) : null}
        <div className="scroll-thin max-h-105 min-h-18 overflow-y-auto px-3 py-2">
          <Surface engine={engine} className={SURFACE} />
        </div>
        {source ? <Suggestions engine={engine} store={triggers} source={source} /> : null}
        <div className="flex items-center gap-2 px-2 pb-2">
          <Button variant="filled" compact onClick={() => void save()} disabled={busy}>{t('common.save')}</Button>
          <Button variant="text" compact onClick={onDone}>{t('common.cancel')}</Button>
        </div>
      </Frame>
    </div>
  )
}

export function RichField({ value, version, label, placeholder, lang, readOnly = false, autoFocus = false, source, onSave, resetOnSave = false, media, images, blocks }: Props) {
  const drawn = { media, images, blocks }
  const [state, setState] = useState({ editing: false, round: 0, focused: false })
  if (state.focused !== autoFocus) setState({ ...state, focused: autoFocus, editing: state.editing || autoFocus })
  const { round } = state
  if (state.editing && !readOnly) {
    return (
      <Editing
        key={`edit-${round}`}
        value={resetOnSave ? null : value}
        label={label}
        lang={lang}
        source={source}
        onSave={onSave}
        drawn={drawn}
        onDone={() => {
          setState({ ...state, editing: false, round: round + 1 })
        }}
      />
    )
  }
  return <Reading key={`read-${version}-${round}`} value={value} label={label} placeholder={placeholder} lang={lang} readOnly={readOnly} drawn={drawn} onEdit={() => setState({ ...state, editing: true })} />
}
