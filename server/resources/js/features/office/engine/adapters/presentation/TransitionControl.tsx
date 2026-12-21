import { useState } from 'react'
import { BlendIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { SelectField, TextField } from '@/ui/Fields'
import { Popover } from '@/ui/Popover'
import { ToolbarButton } from '@/ui/kit'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import type { AdapterContext } from '@/ui/editor/adapter'
import { choices, EFFECTS, knownEffect, readTransition, startEffect, transitionParams, type TransitionDraft } from './transitionModel'
import { useDeckView } from './useDeckView'

const EFFECT_NAMES = {
  none: 'office.deck.transition.none',
  fade: 'office.deck.transition.fade',
  push: 'office.deck.transition.push',
  wipe: 'office.deck.transition.wipe',
  cut: 'office.deck.transition.cut',
} as const
const OPTION_NAMES = {
  '': 'office.deck.transition.default',
  smoothly: 'office.deck.transition.smoothly',
  throughBlack: 'office.deck.transition.throughBlack',
  l: 'office.deck.transition.left',
  r: 'office.deck.transition.right',
  u: 'office.deck.transition.up',
  d: 'office.deck.transition.down',
  lu: 'office.deck.transition.upLeft',
  ru: 'office.deck.transition.upRight',
  ld: 'office.deck.transition.downLeft',
  rd: 'office.deck.transition.downRight',
} as const

function namedOption(value: string): value is keyof typeof OPTION_NAMES {
  return Object.hasOwn(OPTION_NAMES, value)
}

type FormProps = { initial: TransitionDraft; disabled: boolean; index: number; onApply: (params: NonNullable<ReturnType<typeof transitionParams>>) => Promise<boolean> }

function TransitionForm({ initial, disabled, index, onApply }: FormProps) {
  const t = useT()
  const [edits, setDraft] = useState<TransitionDraft | null>(null)
  const draft = edits ?? initial
  const [state, setState] = useState<'idle' | 'pending' | 'error'>('idle')
  const locked = disabled || state === 'pending'
  const params = transitionParams(draft, index)
  const dirty = draft.kind !== initial.kind || draft.option !== initial.option || draft.duration !== initial.duration
  const options = draft.kind === 'unsupported' ? [] : choices(draft.kind)
  const optionLabel = (option: string) => namedOption(option) ? t(OPTION_NAMES[option]) : option
  const apply = async () => {
    if (locked || !params || !dirty) return
    setState('pending')
    try {
      setState(await onApply(params) ? 'idle' : 'error')
    } catch {
      setState('error')
    }
  }

  return (
    <form className="space-y-3" onSubmit={(event) => { event.preventDefault(); void apply() }}>
      <SelectField label={t('office.deck.transition.effect')} disabled={locked} value={draft.kind} onChange={(event) => {
        if (knownEffect(event.target.value)) setDraft(startEffect(event.target.value))
      }}>
        {draft.kind === 'unsupported' && <option value="unsupported" disabled>{t('office.deck.transition.unsupported')}</option>}
        {Object.keys(EFFECTS).filter(knownEffect).map((effect) => <option value={effect} key={effect}>{t(EFFECT_NAMES[effect])}</option>)}
      </SelectField>
      {options.length > 1 && <SelectField label={t('office.deck.transition.option')} disabled={locked} value={draft.option} onChange={(event) => setDraft({ ...draft, option: event.target.value })}>
        {options.map((option) => <option value={option} key={option}>{optionLabel(option)}</option>)}
      </SelectField>}
      {draft.kind !== 'none' && draft.kind !== 'unsupported' && <TextField label={t('office.deck.transition.duration')} type="number" min={0} max={59000} step={1} value={draft.duration} disabled={locked} onChange={(event) => setDraft({ ...draft, duration: event.target.value })} />}
      {state === 'error' && <p role="alert" className="text-sm text-destructive">{t('office.deck.transition.error')}</p>}
      <Button type="submit" variant="filled" compact disabled={locked || !dirty || params === null}>{t('office.deck.transition.apply')}</Button>
    </form>
  )
}

export function TransitionControl({ session, readOnly, collab }: AdapterContext) {
  const t = useT()
  const view = useDeckView(session)
  const [open, setOpen] = useState(false)
  const index = view.current
  const id = view.slides[index]?.id
  const revision = session.state().revision
  const label = t('office.deck.transition.settings')
  const key = open && id !== undefined ? `${id}:${index}:${revision}` : null
  const loaded = useAsyncResult<{ key: string; draft: TransitionDraft | null } | null>(key, async (request) => {
    const data = await session.query('slide.inspect', { index })
    if (!data || typeof data !== 'object' || !('id' in data) || data.id !== id || !('transition' in data)) return { key: request, draft: null }
    return { key: request, draft: readTransition(data.transition) }
  }, null, 0)
  const apply = async (params: NonNullable<ReturnType<typeof transitionParams>>) => {
    if (readOnly || collab || session.route || id === undefined || session.state().revision !== revision) return false
    const data = await session.query('slide.inspect')
    if (!data || typeof data !== 'object' || !('id' in data) || data.id !== id || !('index' in data) || data.index !== params.index || session.state().revision !== revision || session.route) return false
    if (!await session.run('transition.set', params)) return false
    setOpen(false)
    return true
  }
  if (id === undefined) return null

  return (
    <Popover label={label} side="top" align="start" size="menu" open={open} onOpenChange={setOpen} testId="slide-transition" trigger={<ToolbarButton label={label} icon={<BlendIcon className="size-4" />} />}>
      {key && loaded?.key === key && loaded.draft ? <TransitionForm key={key} initial={loaded.draft} index={index} disabled={readOnly || collab} onApply={apply} /> : <p className="text-sm text-muted-foreground" role="status">{t(loaded?.key === key ? 'office.deck.transition.error' : 'office.deck.transition.loading')}</p>}
    </Popover>
  )
}
