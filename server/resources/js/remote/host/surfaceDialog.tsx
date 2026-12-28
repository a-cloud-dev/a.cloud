import { useRef, useState, type FormEvent, type ReactNode, type RefObject } from 'react'
import { flushSync } from 'react-dom'
import { useLocale, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { cn } from '@/ui/cn'
import { Properties, Property } from '@/ui/kit/Properties'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { Section } from '@/ui/Section'
import { Tabs } from '@/ui/Tabs'
import type { DialogAsked, FactAsked, FieldAsked, FieldsAsked } from '../surface/protocol.ts'
import { draftOf, readField, type Draft } from './askedFields.ts'
import { firstKeyOf, tabsOf, tabWith } from './askedTabs.ts'
import { shownKeys, valueOf } from './askedWhen.ts'
import { AskedField } from './surfaceFields.tsx'

type SurfaceAnswered = { values: Record<string, unknown>; changed: string[] }

type Props = { asked: DialogAsked; app: string; answer: (answered: SurfaceAnswered | null) => void }

function focusOn(form: HTMLFormElement | null, key: string | undefined) {
  const field = form?.querySelector<HTMLElement>(`[data-asked="${key}"] :is(input, textarea, button)`)
  field?.focus()
  if (field instanceof HTMLInputElement) field.select()
}

type FieldsProps = { fields: FieldsAsked; columns: 2 | undefined; present: ReadonlySet<string>; draw: (key: string, field: FieldAsked) => ReactNode }

type Drawn = { key: string; part: Exclude<FieldsAsked[string], FactAsked> } | { key: string; facts: FactAsked[] }

const inBlocks = (fields: FieldsAsked, present: ReadonlySet<string>): Drawn[] =>
  Object.entries(fields).reduce<Drawn[]>((blocks, [key, part]) => {
    if (part.kind !== 'fact') return [...blocks, { key, part }]
    if (!present.has(key)) return blocks
    const last = blocks.at(-1)
    return last && 'facts' in last ? [...blocks.slice(0, -1), { ...last, facts: [...last.facts, part] }] : [...blocks, { key, facts: [part] }]
  }, [])

function Facts({ facts, wide }: { facts: readonly FactAsked[]; wide: boolean }) {
  return (
    <div className={cn('min-w-0', wide && 'sm:col-span-2')}>
      <Properties top fits>
        {facts.map(({ label, value }, at) => (
          <Property key={at} label={label}>
            <span className="min-w-0 wrap-anywhere whitespace-pre-line">{value}</span>
          </Property>
        ))}
      </Properties>
    </div>
  )
}

function Fields({ fields, columns, present, draw }: FieldsProps) {
  return (
    <div className={cn('grid content-start items-start gap-3', columns && 'sm:grid-cols-2')}>
      {inBlocks(fields, present).map((block) => {
        const { key } = block
        if ('facts' in block) return <Facts key={key} facts={block.facts} wide={columns !== undefined} />
        const { part } = block
        if (part.kind !== 'section') return present.has(key) ? draw(key, part) : null
        if (!Object.keys(part.fields).some((name) => present.has(name))) return null
        return (
          <Section key={key} title={part.title} className={cn(columns && 'sm:col-span-2')}>
            <Fields fields={part.fields} columns={columns} present={present} draw={draw} />
          </Section>
        )
      })}
    </div>
  )
}

function AskedForm({ asked, answer, form }: Omit<Props, 'app'> & { form: RefObject<HTMLFormElement | null> }) {
  const t = useT()
  const locale = useLocale()
  const tabs = tabsOf(asked)
  const [drafts, setDrafts] = useState<Record<string, Draft>>({})
  const [found, setFound] = useState<Record<string, string | null>>({})
  const told = new Map(Object.entries({ ...asked.errors, ...found }))
  const [opened, setOpened] = useState<number | null>(null)
  const shown = opened ?? tabWith(asked, firstKeyOf(asked, shownKeys(asked, valueOf(asked, {}, locale))))
  const present = shownKeys(asked, valueOf(asked, drafts, locale))
  const fields = tabs.flatMap(({ named }) => named).filter(([key]) => present.has(key))

  const isTouched = (key: string) => Object.hasOwn(drafts, key)
  const draftFor = (key: string, field: FieldAsked): Draft => (isTouched(key) ? (drafts[key] ?? null) : draftOf(field, locale))
  const change = (key: string, draft: Draft) => {
    setDrafts((all) => ({ ...all, [key]: draft }))
    setFound((all) => ({ ...all, [key]: null }))
  }
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (asked.confirm === undefined) return answer(null)
    const read = fields.map(([key, field]) => ({ key, ...readField(field, draftFor(key, field), isTouched(key), locale) }))
    const wrong = new Map(read.flatMap((one): [string, string][] => ('fault' in one ? [[one.key, t(`field.invalid.${one.fault.reason}`, { limit: one.fault.limit ?? '' })]] : [])))
    if (wrong.size > 0) {
      const key = [...(tabs[shown]?.named ?? []), ...fields].find(([name]) => wrong.has(name))?.[0]
      flushSync(() => {
        setFound(Object.fromEntries(fields.map(([name]) => [name, wrong.get(name) ?? null])))
        setOpened(tabWith(asked, key))
      })
      return focusOn(form.current, key)
    }
    answer({ values: Object.fromEntries(read.flatMap((one) => ('value' in one ? [[one.key, one.value]] : []))), changed: fields.flatMap(([key, { kind }]) => (kind !== 'password' && isTouched(key) ? [key] : [])) })
  }
  const draw = (key: string, field: FieldAsked) => (
    <div key={key} data-asked={key} className={cn('min-w-0', asked.columns && field.kind === 'textarea' && 'sm:col-span-2')}>
      <AskedField field={field} draft={draftFor(key, field)} error={told.get(key) ?? undefined} change={(draft) => change(key, draft)} />
    </div>
  )

  return (
    <form ref={form} noValidate onSubmit={submit} className="grid gap-3">
      {asked.error ? <Callout tone="danger">{asked.error}</Callout> : null}
      {asked.tabs ? <Tabs label={asked.title} value={String(shown)} tabs={tabs.map(({ title }, at) => ({ id: String(at), label: title }))} onChange={(id) => setOpened(Number(id))} /> : null}
      <div className="grid">
        {tabs.map((tab, at) => (
          <div key={at} role={asked.tabs ? 'tabpanel' : undefined} aria-label={asked.tabs ? tab.title : undefined} className={cn('col-start-1 row-start-1 min-w-0', at !== shown && 'invisible')}>
            <Fields fields={tab.fields} columns={asked.columns} present={present} draw={draw} />
          </div>
        ))}
      </div>
      <DialogActions>
        {asked.confirm === undefined ? null : <Button onClick={() => answer(null)}>{t('common.cancel')}</Button>}
        <Button type="submit" variant={asked.danger ? 'danger' : 'filled'}>
          {asked.confirm ?? t('common.close')}
        </Button>
      </DialogActions>
    </form>
  )
}

export function SurfaceDialog({ asked, app, answer }: Props) {
  const t = useT()
  const locale = useLocale()
  const form = useRef<HTMLFormElement>(null)
  const begin = () => {
    const first = firstKeyOf(asked, shownKeys(asked, valueOf(asked, {}, locale)))
    if (first !== undefined) return focusOn(form.current, first)
    form.current?.querySelector<HTMLElement>(asked.danger ? 'button:not([type="submit"])' : 'button[type="submit"]')?.focus()
  }
  return (
    <Dialog title={asked.title} description={asked.description} note={t('plugin.from', { name: app })} focusFirstField={begin} onClose={() => answer(null)}>
      <AskedForm asked={asked} answer={answer} form={form} />
    </Dialog>
  )
}
