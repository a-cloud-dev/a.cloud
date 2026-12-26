import { LinkIcon, PlusIcon, Redo2Icon, SheetIcon, Undo2Icon } from 'lucide-react'
import { Menu, type MenuEntry } from '../../Menu'
import { Select, ToolbarButton } from '../../kit'
import { insertTable } from '../commands/insert'
import { NORMAL, TEXT_STYLES, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import { ListTools, MarkTool, Tool, useToolbar } from '../Tools'
import { useT, type MessageKey } from '@/i18n'
import { offered, runItem, type SlashActions } from './slash'

type Props = { engine: TextEngine; actions: SlashActions; onLink: () => void }

const STYLE_LABEL: Record<string, MessageKey> = { Normal: 'rt.style.Normal', Heading1: 'rt.style.Heading1', Heading2: 'rt.style.Heading2', Heading3: 'rt.style.Heading3' }

export function Toolbar({ engine, actions, onLink }: Props) {
  const t = useT()
  const state = useToolbar(engine)
  const current = TEXT_STYLES.find((style) => style.id === state.style.id) ?? NORMAL
  const styleOptions = TEXT_STYLES.map((style) => ({ value: style.id, label: t(STYLE_LABEL[style.id] ?? 'rt.style.Normal') }))
  const insert: MenuEntry[] = offered(actions)
    .filter((item) => !item.id.startsWith('h'))
    .map((item) => ({ id: item.id, label: t(item.label), icon: item.icon, description: t(item.hint), onSelect: () => runItem(engine, item, actions) }))
  return (
    <div role="toolbar" aria-label={t('rt.toolbar')} className="flex flex-wrap items-center gap-0.5">
      <Tool icon={Undo2Icon} label={t('rt.undo')} shortcut="Ctrl+Z" disabled={!state.canUndo} onClick={() => void engine.undo()} />
      <Tool icon={Redo2Icon} label={t('rt.redo')} shortcut="Ctrl+Y" disabled={!state.canRedo} onClick={() => void engine.redo()} />
      <Select
        label={t('rt.style')}
        value={current.id}
        options={styleOptions}
        width={120}
        onChange={(id) => {
          const style = TEXT_STYLES.find((entry) => entry.id === id)
          if (style) engine.exec(setStyle(style, engine.resolver))
        }}
      />
      <MarkTool engine={engine} mark="bold" shortcut="Ctrl+B" />
      <MarkTool engine={engine} mark="italic" shortcut="Ctrl+I" />
      <MarkTool engine={engine} mark="underline" shortcut="Ctrl+U" />
      <Tool icon={LinkIcon} label={t('rt.link')} shortcut="Ctrl+K" pressed={state.link !== null} onClick={onLink} />
      <ListTools engine={engine} />
      <Tool icon={SheetIcon} label={t('rt.slash.table')} onClick={() => void engine.exec(insertTable(3, 3, 460))} />
      <Menu restoreFocus={false} trigger={<ToolbarButton icon={PlusIcon} label={t('rt.insertMenu')} text={t('rt.insertMenu')} menu />} entries={insert} />
    </div>
  )
}
