import { useSyncExternalStore } from 'react'
import { BoldIcon, ItalicIcon, LinkIcon, ListChecksIcon, ListIcon, ListOrderedIcon, PlusIcon, Redo2Icon, SheetIcon, UnderlineIcon, Undo2Icon } from 'lucide-react'
import { Icon } from '../../Icon'
import { Menu, type MenuEntry } from '../../Menu'
import { Select, ToolbarButton } from '../../kit'
import { insertTable } from '../commands/insert'
import { toggleList } from '../commands/lists'
import { toggle } from '../commands/marks'
import { NORMAL, TEXT_STYLES, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import { useLabels, type RichTextLabel } from '../labels'
import { offered, runItem, type SlashActions } from './slash'

type Props = { engine: TextEngine; actions: SlashActions; onLink: () => void }

const STYLE_LABEL: Record<string, RichTextLabel> = { Normal: 'style.Normal', Heading1: 'style.Heading1', Heading2: 'style.Heading2', Heading3: 'style.Heading3' }

export function Toolbar({ engine, actions, onLink }: Props) {
  const t = useLabels()
  const state = useSyncExternalStore(engine.subscribe, engine.getToolbar, engine.getToolbar)
  const current = TEXT_STYLES.find((style) => style.id === state.style.id) ?? NORMAL
  const styleOptions = TEXT_STYLES.map((style) => ({ value: style.id, label: t(STYLE_LABEL[style.id] ?? 'style.Normal') }))
  const insert: MenuEntry[] = offered(actions)
    .filter((item) => !item.id.startsWith('h'))
    .map((item) => ({ id: item.id, label: t(item.label), icon: item.icon, description: t(item.hint), onSelect: () => runItem(engine, item, actions) }))
  const keep = (event: { preventDefault: () => void }) => event.preventDefault()
  return (
    <div role="toolbar" aria-label={t('toolbar')} className="flex flex-wrap items-center gap-0.5">
      <ToolbarButton icon={<Icon icon={Undo2Icon} size={20} />} label={t('undo')} shortcut="Ctrl+Z" disabled={!state.canUndo} onMouseDown={keep} onClick={() => void engine.undo()} />
      <ToolbarButton icon={<Icon icon={Redo2Icon} size={20} />} label={t('redo')} shortcut="Ctrl+Y" disabled={!state.canRedo} onMouseDown={keep} onClick={() => void engine.redo()} />
      <Select
        label={t('style')}
        value={current.id}
        options={styleOptions}
        width={120}
        onChange={(id) => {
          const style = TEXT_STYLES.find((entry) => entry.id === id)
          if (style) engine.exec(setStyle(style, engine.resolver))
        }}
      />
      <ToolbarButton icon={<Icon icon={BoldIcon} size={20} />} label={t('bold')} shortcut="Ctrl+B" pressed={state.bold} onMouseDown={keep} onClick={() => void engine.exec(toggle('bold'))} />
      <ToolbarButton icon={<Icon icon={ItalicIcon} size={20} />} label={t('italic')} shortcut="Ctrl+I" pressed={state.italic} onMouseDown={keep} onClick={() => void engine.exec(toggle('italic'))} />
      <ToolbarButton icon={<Icon icon={UnderlineIcon} size={20} />} label={t('underline')} shortcut="Ctrl+U" pressed={state.underline} onMouseDown={keep} onClick={() => void engine.exec(toggle('underline'))} />
      <ToolbarButton icon={<Icon icon={LinkIcon} size={20} />} label={t('link')} shortcut="Ctrl+K" pressed={state.link !== null} onMouseDown={keep} onClick={onLink} />
      <ToolbarButton icon={<Icon icon={ListIcon} size={20} />} label={t('slash.bullets')} pressed={state.list === 'bullet'} onMouseDown={keep} onClick={() => void engine.exec(toggleList('bullet'))} />
      <ToolbarButton icon={<Icon icon={ListOrderedIcon} size={20} />} label={t('slash.numbers')} pressed={state.list === 'ordered'} onMouseDown={keep} onClick={() => void engine.exec(toggleList('ordered'))} />
      <ToolbarButton icon={<Icon icon={ListChecksIcon} size={20} />} label={t('slash.todo')} pressed={state.list === 'check'} onMouseDown={keep} onClick={() => void engine.exec(toggleList('check'))} />
      <ToolbarButton icon={<Icon icon={SheetIcon} size={20} />} label={t('slash.table')} onMouseDown={keep} onClick={() => void engine.exec(insertTable(3, 3, 460))} />
      <Menu restoreFocus={false} trigger={<ToolbarButton icon={<Icon icon={PlusIcon} size={20} />} label={t('insertMenu')} text={t('insertMenu')} menu />} entries={insert} />
    </div>
  )
}
