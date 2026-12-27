import { useEffect, useId, useRef } from 'react'
import { cn } from '../../cn'
import { Frame } from '../../Box'
import { useCreated } from '../../hooks/useCreated'
import { createCompactEngine } from '../engine/compact'
import { Surface } from '../engine/Surface'
import type { TextEngine } from '../engine/TextEngine'
import type { DocNode } from '../model/wire'
import { isBlank } from './blank'
import { FieldTools } from './FieldTools'
import surface from '../surface.module.css'
import styles from '../richtext.module.css'

type Props = {
  value: DocNode | null
  label: string
  placeholder?: string
  lang: string
  autoFocus?: boolean
  media?: (src: string) => string
  onChange: (value: DocNode | null) => void
}

export function RichInput({ value, label, placeholder, lang, autoFocus = false, media, onChange }: Props) {
  const labelId = useId()
  const told = useRef(onChange)
  useEffect(() => {
    told.current = onChange
  }, [onChange])
  const engine = useCreated(() => {
    const made: TextEngine = createCompactEngine(value, {
      readOnly: false,
      label,
      lang,
      media,
      onChange: () => {
        const { doc } = made.model()
        told.current(isBlank(doc) ? null : doc)
      },
    })
    return made
  })
  useEffect(() => {
    if (autoFocus) engine.focus()
  }, [engine, autoFocus])
  return (
    <div data-slot="field" data-typing-area className="flex w-full flex-col gap-1">
      <span id={labelId} className="text-xs font-medium text-muted-foreground">{label}</span>
      <Frame tone="field" role="group" aria-labelledby={labelId} className="rounded-md">
        <FieldTools engine={engine} history={false} />
        <div className="scroll-thin relative max-h-105 min-h-18 overflow-y-auto px-3 py-2">
          {placeholder && (value === null || isBlank(value)) ? <span aria-hidden className="pointer-events-none absolute text-base text-subtle">{placeholder}</span> : null}
          <Surface engine={engine} className={cn(surface.surface, styles.field, 'text-foreground')} />
        </div>
      </Frame>
    </div>
  )
}
