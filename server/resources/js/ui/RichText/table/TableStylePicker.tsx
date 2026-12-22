import { useState } from 'react'
import type { Node as PmNode } from 'prosemirror-model'
import { TableIcon } from 'lucide-react'
import { Icon } from '../../Icon'
import { useLabels, type RichTextLabel } from '../labels'
import { Gallery, ToolbarButton } from '../../kit'
import { Popover } from '../../Popover'
import type { TextEngine } from '../engine/TextEngine'
import { TableSample } from './TableSample'
import { applyTemplate, TABLE_TEMPLATES } from './templates'
import { restoreTable, tableAt } from './tableOps'

const NAMES: Record<string, RichTextLabel> = {
  plain: 'table.style.plain',
  header: 'table.style.header',
  banded: 'table.style.banded',
  gray: 'table.style.gray',
  green: 'table.style.green',
  amber: 'table.style.amber',
}

type Open = { anchor: HTMLElement; snapshot: PmNode }

export function TableStylePicker({ engine }: { engine: TextEngine }) {
  const t = useLabels()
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
        label={t('table.styles')}
        menu
        width={44}
        onClick={(event) => {
          const found = tableAt(engine.getState())
          if (found) setOpen({ anchor: event.currentTarget, snapshot: found.node })
        }}
      />
      <Popover target={open?.anchor ?? null} onOpenChange={close} label={t('table.styles')} restoreFocus={false}>
        <Gallery
          columns={3}
          items={TABLE_TEMPLATES.map((template) => ({ id: template.id, label: t(NAMES[template.id] ?? 'table.style.plain'), preview: <TableSample template={template} /> }))}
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
