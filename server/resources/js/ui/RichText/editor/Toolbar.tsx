import { useSyncExternalStore } from 'react'
import { BoldIcon, ItalicIcon, LinkIcon, ListChecksIcon, ListIcon, ListOrderedIcon, PlusIcon, Redo2Icon, SheetIcon, UnderlineIcon, Undo2Icon } from 'lucide-react'
import { Menu, type MenuEntry } from '../../Menu'
import { Select, ToolbarButton } from '../../kit'
import { insertTable } from '../commands/insert'
import { toggleList } from '../commands/lists'
import { toggle } from '../commands/marks'
import { NORMAL, TEXT_STYLES, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import { useT, type MessageKey } from '@/i18n'
import { offered, runItem, type SlashActions } from './slash'

type Props = { engine: TextEngine; actions: SlashActions; onLink: () => void }

const STYLE_LABEL: Record<string, MessageKey> = { Normal: 'rt.style.Normal', Heading1: 'rt.style.Heading1', Heading2: 'rt.style.Heading2', Heading3: 'rt.style.Heading3' }

export function Toolbar({ engine, actions, onLink }: Props) {
  const t = useT()
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const current = TEXT_STYLES.find((style) => style.id === state.style.id) ?? NORMAL
  const styleOptions = TEXT_STYLES.map((style) => ({ value: style.id, label: t(STYLE_LABEL[style.id] ?? 'rt.style.Normal') }))
  const insert: MenuEntry[] = offered(actions)
    .filter((item) => !item.id.startsWith('h'))
    .map((item) => ({ id: item.id, label: t(item.label), icon: item.icon, description: t(item.hint), onSelect: () => runItem(engine, item, actions) }))
  const keep = (event: { preventDefault: () => void }) => event.preventDefault()
  return (
    <div role="toolbar" aria-label={t('rt.toolbar')} className="flex flex-wrap items-center gap-0.5">
      <ToolbarButton icon={Undo2Icon} label={t('rt.undo')} shortcut="Ctrl+Z" disabled={!state.canUndo} onMouseDown={keep} onClick={() => void engine.undo()} />
      <ToolbarButton icon={Redo2Icon} label={t('rt.redo')} shortcut="Ctrl+Y" disabled={!state.canRedo} onMouseDown={keep} onClick={() => void engine.redo()} />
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
      <ToolbarButton icon={BoldIcon} label={t('rt.bold')} shortcut="Ctrl+B" pressed={state.bold} onMouseDown={keep} onClick={() => void engine.exec(toggle('bold'))} />
      <ToolbarButton icon={ItalicIcon} label={t('rt.italic')} shortcut="Ctrl+I" pressed={state.italic} onMouseDown={keep} onClick={() => void engine.exec(toggle('italic'))} />
      <ToolbarButton icon={UnderlineIcon} label={t('rt.underline')} shortcut="Ctrl+U" pressed={state.underline} onMouseDown={keep} onClick={() => void engine.exec(toggle('underline'))} />
      <ToolbarButton icon={LinkIcon} label={t('rt.link')} shortcut="Ctrl+K" pressed={state.link !== null} onMouseDown={keep} onClick={onLink} />
      <ToolbarButton icon={ListIcon} label={t('rt.slash.bullets')} pressed={state.list === 'bullet'} onMouseDown={keep} onClick={() => void engine.exec(toggleList('bullet'))} />
      <ToolbarButton icon={ListOrderedIcon} label={t('rt.slash.numbers')} pressed={state.list === 'ordered'} onMouseDown={keep} onClick={() => void engine.exec(toggleList('ordered'))} />
      <ToolbarButton icon={ListChecksIcon} label={t('rt.slash.todo')} pressed={state.list === 'check'} onMouseDown={keep} onClick={() => void engine.exec(toggleList('check'))} />
      <ToolbarButton icon={SheetIcon} label={t('rt.slash.table')} onMouseDown={keep} onClick={() => void engine.exec(insertTable(3, 3, 460))} />
      <Menu restoreFocus={false} trigger={<ToolbarButton icon={PlusIcon} label={t('rt.insertMenu')} text={t('rt.insertMenu')} menu />} entries={insert} />
    </div>
  )
}
