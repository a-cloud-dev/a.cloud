import { useReducer } from 'react'
import { MinusIcon, PlusIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Checkbox, SelectField, TextField } from '@/ui/Fields'
import type { AdapterContext } from '@/ui/editor/adapter'
import { runCommand } from '@/ui/editor/model/run'
import { MAX_SORT_LEVELS, sortParameters, sortRange, type SortLevel } from './customSort'
import { useGridView } from './useGridView'
import type { GridView } from './types'

type Props = AdapterContext & { panel: string; onClose: () => void }

export const CUSTOM_SORT_PANEL = 'grid-custom-sort'

export function CustomSortPanel(props: Props) {
  if (props.panel !== CUSTOM_SORT_PANEL) return null
  return <SortDialog {...props} />
}

function SortDialog({ session, readOnly, collab, onClose }: Props) {
  const view = useGridView(session, { rows: 1, cols: 1 }, null, true)
  if (!view) return null
  return <SortForm key={view.sheet} session={session} view={view} locked={readOnly || collab} onClose={onClose} />
}

type Form = { range: string; header: boolean; matchCase: boolean; levels: SortLevel[]; phase: 'idle' | 'busy' | 'failed' }

function mergeForm(state: Form, update: Partial<Form>): Form {
  return { ...state, ...update }
}

function SortForm({ session, view, locked, onClose }: Pick<Props, 'session' | 'onClose'> & {
  view: GridView
  locked: boolean
}) {
  const t = useT()
  const initial = sortRange(view.ranges.length === 1 ? view.ranges[0] : '')
  const [{ range, header, matchCase, levels, phase }, update] = useReducer(mergeForm, {
    range: initial?.reference ?? '',
    header: true,
    matchCase: false,
    levels: [{ column: initial?.columns[0] ?? '', order: 'asc' }],
    phase: 'idle',
  })
  const busy = phase === 'busy'
  const source = sortRange(range)
  const next = source?.columns.find((column) => !levels.some((level) => level.column === column))
  const parameters = sortParameters(range, header, matchCase, levels)
  const disabled = locked || busy
  const patch = (index: number, change: Partial<SortLevel>) => update({ levels: levels.map((level, i) => i === index ? { ...level, ...change } : level) })
  const sort = async () => {
    if (!parameters || disabled || !session.commands().find((command) => command.id === 'data.sort')?.enabled) return
    update({ phase: 'busy' })
    try {
      if (await runCommand(session, 'data.sort', { ...parameters, sheet: view.sheetName })) onClose()
      else update({ phase: 'failed' })
    } catch {
      update({ phase: 'failed' })
    }
  }
  return (
    <Dialog open onOpenChange={(open) => { if (!open && !busy) onClose() }} title={t('office.grid.customSort.title')}
      description={t('office.grid.customSort.description', { sheet: view.sheetName })} fullOnPhone
      actions={<><Button variant="outlined" disabled={busy} onClick={onClose}>{t('office.grid.customSort.cancel')}</Button><Button variant="filled" disabled={disabled || !parameters} onClick={() => void sort()}>{t('office.grid.customSort.apply')}</Button></>}>
      <div className="flex flex-col gap-3">
        <TextField label={t('office.grid.customSort.range')} value={range} disabled={disabled}
          helper={t('office.grid.customSort.rangeHint')} onChange={(event) => {
            const value = event.target.value
            const parsed = sortRange(value)
            const nextLevels = parsed && levels.some(({ column }) => !parsed.columns.includes(column))
              ? [{ column: parsed.columns[0], order: 'asc' as const }] : levels
            update({ range: value, levels: nextLevels })
          }} />
        <Checkbox label={t('office.grid.customSort.header')} checked={header} disabled={disabled} onChange={(event) => update({ header: event.target.checked })} />
        <Checkbox label={t('office.grid.customSort.case')} checked={matchCase} disabled={disabled} onChange={(event) => update({ matchCase: event.target.checked })} />
        {levels.map((level, index) => (
          <div className="flex items-end gap-2" key={index}>
            <div className="min-w-0 flex-1"><SelectField label={t('office.grid.customSort.column', { n: index + 1 })} value={level.column} disabled={disabled || !source}
              onChange={(event) => patch(index, { column: event.target.value })}>
              {(source?.columns ?? []).filter((column) => column === level.column || !levels.some((other) => other.column === column))
                .map((column) => <option value={column} key={column}>{column}</option>)}
            </SelectField></div>
            <div className="min-w-0 flex-1"><SelectField label={t('office.grid.customSort.order', { n: index + 1 })} value={level.order} disabled={disabled}
              onChange={(event) => patch(index, { order: event.target.value === 'desc' ? 'desc' : 'asc' })}>
              <option value="asc">{t('office.grid.customSort.asc')}</option><option value="desc">{t('office.grid.customSort.desc')}</option>
            </SelectField></div>
            <Button icon={MinusIcon} aria-label={t('office.grid.customSort.remove', { n: index + 1 })} disabled={disabled || levels.length <= 1}
              onClick={() => update({ levels: levels.filter((_, position) => position !== index) })} />
          </div>
        ))}
        <Button icon={PlusIcon} align="start" disabled={disabled || levels.length >= MAX_SORT_LEVELS || !next}
          onClick={() => { if (next) update({ levels: [...levels, { column: next, order: 'asc' }] }) }}>{t('office.grid.customSort.add')}</Button>
        {locked ? <p role="status" className="text-sm text-muted-foreground">{t('office.grid.customSort.locked')}</p> : null}
        {phase === 'failed' ? <p role="alert" className="text-sm text-destructive">{t('office.grid.customSort.failed')}</p> : null}
      </div>
    </Dialog>
  )
}
