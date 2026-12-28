import { useEffect, useId, useRef } from 'react'
import { cn } from '../../cn'
import { Frame } from '../../Box'
import { useCreated } from '../../hooks/useCreated'
import { createCompactEngine } from '../engine/compact'
import { Surface } from '../engine/Surface'
import type { TextEngine } from '../engine/TextEngine'
import type { DocNode } from '../model/wire'
import { TriggerStore } from '../plugins/trigger'
import { isBlank } from './blank'
import type { Room } from '../ToolsFrame'
import { FieldTools } from './FieldTools'
import { MarkedTools } from './MarkedTools'
import { Suggestions, type Source } from './Suggestions'
import surface from '../surface.module.css'
import styles from '../richtext.module.css'

type Props = Room & {
  value: DocNode | null
  label: string
  placeholder?: string
  lang: string
  autoFocus?: boolean
  media?: (src: string) => string
  source?: Source
  quiet?: boolean
  onChange: (value: DocNode | null) => void
}

export function RichInput({ value, label, placeholder, lang, autoFocus = false, media, source, onChange, fills = false, tools, quiet = false }: Props) {
  const labelId = useId()
  const told = useRef(onChange)
  useEffect(() => {
    told.current = onChange
  }, [onChange])
  const triggers = useCreated(() => new TriggerStore())
  const engine = useCreated(() => {
    const made: TextEngine = createCompactEngine(value, {
      readOnly: false,
      label,
      lang,
      media,
      triggers: source ? triggers : undefined,
      onChange: () => {
        const { doc } = made.model()
        told.current(isBlank(doc) ? null : doc)
      },
    })
    return made
  })
  useEffect(() => {
    if (autoFocus) engine.begin()
  }, [engine, autoFocus])
  return (
    <div data-slot="field" data-typing-area className={cn('flex w-full flex-col gap-1', fills && 'grow')}>
      <span id={labelId} className={quiet && placeholder ? 'sr-only' : 'text-xs font-medium text-muted-foreground'}>{label}</span>
      <Frame tone="field" role="group" aria-labelledby={labelId} className={cn('relative flex flex-col rounded-md', fills && 'grow')}>
        <div className={cn('relative px-3', quiet ? 'min-h-control py-1.5 pr-11' : 'min-h-18 py-2', fills ? 'flex grow flex-col' : 'scroll-thin max-h-105 overflow-y-auto')}>
          {placeholder && (value === null || isBlank(value)) ? <span aria-hidden className="pointer-events-none absolute text-base text-subtle">{placeholder}</span> : null}
          <Surface engine={engine} className={cn(surface.surface, styles.field, 'text-foreground', fills && cn(styles.fills, 'flex grow flex-col'))} />
        </div>
        {quiet ? <MarkedTools engine={engine} fills={fills} /> : <FieldTools engine={engine} history={false} fills={fills} tools={tools} />}
        {source ? <Suggestions engine={engine} store={triggers} source={source} /> : null}
      </Frame>
    </div>
  )
}
