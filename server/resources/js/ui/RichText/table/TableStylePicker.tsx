import { useState } from 'react'
import type { Node as PmNode } from 'prosemirror-model'
import { TableIcon } from 'lucide-react'
import { Icon } from '../../Icon'
import { useT, type MessageKey } from '@/i18n'
import { Gallery, ToolbarButton } from '../../kit'
import { Popover } from '../../Popover'
import type { TextEngine } from '../engine/TextEngine'
import { TableSample } from './TableSample'
import { applyTemplate, TABLE_TEMPLATES } from './templates'
import { restoreTable, tableAt } from './tableOps'

const NAMES: Record<string, MessageKey> = {
  plain: 'rt.table.style.plain',
  header: 'rt.table.style.header',
  banded: 'rt.table.style.banded',
  gray: 'rt.table.style.gray',
  green: 'rt.table.style.green',
  amber: 'rt.table.style.amber',
}

type Open = { anchor: HTMLElement; snapshot: PmNode }

export function TableStylePicker({ engine }: { engine: TextEngine }) {
  const t = useT()
  const [open, setOpen] = useState<Open | null>(null)
  const revert = () => {
    if (open) void engine.exec(restoreTable(open.snapshot))
  }
  const close = () => {
    revert()
    setOpen(null)
  }
  return (
    <>
      <ToolbarButton
        tabIndex={-1}
        icon={<Icon icon={TableIcon} size={20} />}
        label={t('rt.table.styles')}
        menu
        width={44}
        onClick={(event) => {
          const found = tableAt(engine.getState())
          if (found) setOpen({ anchor: event.currentTarget, snapshot: found.node })
        }}
      />
      <Popover target={open?.anchor ?? null} onOpenChange={close} label={t('rt.table.styles')} restoreFocus={false}>
        <Gallery
          columns={3}
          items={TABLE_TEMPLATES.map((template) => ({ id: template.id, label: t(NAMES[template.id] ?? 'rt.table.style.plain'), preview: <TableSample template={template} /> }))}
          onHighlight={(id) => {
            const template = TABLE_TEMPLATES.find((candidate) => candidate.id === id)
            if (template) void engine.exec(applyTemplate(template, false))
            else revert()
          }}
          onPick={(id) => {
            const template = TABLE_TEMPLATES.find((candidate) => candidate.id === id)
            revert()
            setOpen(null)
            if (template) void engine.exec(applyTemplate(template))
          }}
        />
      </Popover>
    </>
  )
}
