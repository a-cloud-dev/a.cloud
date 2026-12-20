import { useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { ChevronDownIcon, ChevronUpIcon, EllipsisIcon } from 'lucide-react'
import { Button } from '@/ui/Button'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { ToolbarDivider } from '@/ui/ToolbarDivider'
import { ToolbarButton } from '@/ui/kit'
import { useElementSize } from '@/ui/hooks/useElementSize'
import { cn } from '@/ui/shadcn/utils'
import type { MenuGroup } from '../engine/commands'
import type { EngineSession } from '../engine/session'
import type { CommandDescriptor } from '../engine/types'
import { entryFor, execute, isBlocked, isPlain, menuTabs, shortcutLabel, type Runner } from '../model/commandModel'

type Props = { session: EngineSession; runner: Runner; apple: boolean; extras: Readonly<Record<string, ReactNode>>; extraWidth: number; trailing?: ReactNode; compactTabs?: boolean; taskActive?: boolean; taskHost?: (element: HTMLDivElement | null) => void }

function quickWidth(count: number): number {
  return count * 36 + 24
}

const BUTTON_PX = 36
const DIVIDER_PX = 21
const PAD_PX = 28

function splitGroup(group: MenuGroup, runner: Runner) {
  const quick = new Set(runner.adapter.quick.map((tool) => tool.id))
  const plain = group.commands.filter((command) => isPlain(command) && !quick.has(command.id))
  const shown = plain.filter((command) => runner.adapter.icons[command.id] !== undefined)
  const rest = plain.filter((command) => runner.adapter.icons[command.id] === undefined)
  return { plain, shown, rest }
}

function widthOf(group: MenuGroup, runner: Runner): number {
  const { plain, shown, rest } = splitGroup(group, runner)
  const icons = shown.length
  const menu = icons === 0 && rest.length > 0 ? runner.labels.group(group.name).length * 8 + 44 : 0
  const single = plain.length === 1 && icons === 1 ? plain[0] : undefined
  const labelWidth = single ? runner.labels.command(single.id, single.label).length * 7 + 12 : 0
  return icons * BUTTON_PX + menu + labelWidth + DIVIDER_PX
}

function fitting(groups: readonly MenuGroup[], runner: Runner, available: number): { shown: MenuGroup[]; hidden: MenuGroup[] } {
  const shown: MenuGroup[] = []
  let used = 0
  let at = 0
  for (; at < groups.length; at += 1) {
    const group = groups[at]
    if (!group) continue
    const cost = widthOf(group, runner)
    if (used + cost > available - 44) break
    used += cost
    shown.push(group)
  }
  return { shown, hidden: groups.slice(at) }
}

export function overflowEntries(shown: readonly MenuGroup[], hidden: readonly MenuGroup[], runner: Runner, apple: boolean): MenuEntry[] {
  const buckets: { id: string; label: string; commands: CommandDescriptor[] }[] = []
  for (const group of shown) {
    const parts = splitGroup(group, runner)
    if (parts.shown.length > 0 && parts.rest.length > 0) {
      buckets.push({ id: `rest:${group.name}`, label: runner.labels.group(group.name), commands: parts.rest })
    }
  }
  for (const group of hidden) {
    const commands = splitGroup(group, runner).plain
    if (commands.length > 0) {
      buckets.push({ id: `hidden:${group.name}`, label: runner.labels.group(group.name), commands })
    }
  }
  if (buckets.length === 1 && buckets[0]) {
    return buckets[0].commands.map((command) => entryFor(command, runner, apple))
  }
  return buckets.map((bucket) => ({
    id: bucket.id,
    label: bucket.label,
    submenu: bucket.commands.map((command) => entryFor(command, runner, apple)),
  }))
}

type ButtonProps = { command: CommandDescriptor; runner: Runner; apple: boolean; pressed: boolean | undefined; disabled: boolean; showLabel: boolean }

function CommandButton({ command, runner, apple, pressed, disabled, showLabel }: ButtonProps) {
  const Glyph = runner.adapter.icons[command.id]
  if (!Glyph) return null
  const label = runner.labels.command(command.id, command.label)
  return <ToolbarButton label={label} text={showLabel ? label : undefined} shortcut={shortcutLabel(command, apple)} icon={<Glyph className="size-4" />} pressed={pressed} disabled={disabled} onClick={execute(runner, command)} />
}

function Group({ group, runner, apple, history }: { group: MenuGroup; runner: Runner; apple: boolean; history: { undo: boolean; redo: boolean } }) {
  const { plain, shown, rest } = splitGroup(group, runner)
  const name = runner.labels.group(group.name)
  if (plain.length === 0) return null
  return (
    <div role="group" aria-label={name} className="flex shrink-0 items-center gap-0.5">
      {shown.map((command) => (
        <CommandButton key={command.id} command={command} runner={runner} apple={apple} showLabel={plain.length === 1} pressed={runner.adapter.checked(runner.format, command.id)} disabled={isBlocked(command, runner.readOnly, runner.collab) || (command.id === 'edit.undo' && !history.undo) || (command.id === 'edit.redo' && !history.redo)} />
      ))}
      {shown.length === 0 && rest.length > 0 ? (
        <Menu
          trigger={<ToolbarButton label={name} text={name} menu />}
          entries={rest.map((command) => entryFor(command, runner, apple))}
        />
      ) : null}
    </div>
  )
}

export function EditorRibbon({ session, runner, apple, extras, extraWidth, trailing, compactTabs, taskActive, taskHost }: Props) {
  const row = useRef<HTMLDivElement>(null)
  const size = useElementSize(row)
  const commands = useSyncExternalStore(session.subscribe, session.commands, session.commands)
  const state = useSyncExternalStore(session.subscribe, session.state, session.state)
  const [chosen, choose] = useState<string | null>(null)
  const [collapsed, setCollapsed] = useState(false)
  const tabs = menuTabs(commands, runner.adapter)
  const active = tabs.find((tab) => tab.name === chosen) ?? tabs[0]
  const extra = active ? extras[active.name] : undefined
  const showExtra = extra !== undefined && size.width >= 680
  const reserved = quickWidth(runner.adapter.quick.length) + (showExtra ? extraWidth : 0)
  const { shown, hidden } = fitting(active?.groups ?? [], runner, size.width - PAD_PX - reserved)
  const more = overflowEntries(shown, hidden, runner, apple)
  const quick = runner.adapter.quick.flatMap((tool) => {
    const command = commands.find((candidate) => candidate.id === tool.id)
    return command && 'icon' in tool ? [{ command, Glyph: tool.icon }] : []
  })
  const selectTab = (name: string) => {
    choose(name)
    if (collapsed) setCollapsed(false)
  }
  const toggleLabel = collapsed ? (runner.labels.expandToolbar ?? runner.labels.more) : (runner.labels.collapseToolbar ?? runner.labels.more)
  return (
    <div className="border-b border-border bg-background print:hidden">
      <div className="flex h-9 min-w-0 items-center gap-1 border-b border-border bg-sidebar px-3">
        {compactTabs && active ? (
          <div className="min-w-0 flex-1">
            <Menu
              trigger={<ToolbarButton label={runner.labels.menus} text={runner.labels.tab(active.name)} menu className="max-w-full" />}
              entries={tabs.map((tab) => ({ id: tab.name, label: runner.labels.tab(tab.name), selected: tab.name === active.name, onSelect: () => selectTab(tab.name) }))}
            />
          </div>
        ) : (
          <div role="tablist" aria-label={runner.labels.menus} className="flex h-full min-w-0 flex-1 items-center gap-0.5 overflow-x-auto scrollbar-none">
            {tabs.map((tab) => {
              const selected = tab.name === active?.name && !collapsed
              return (
                <Button
                  key={tab.name}
                  variant="text"
                  compact
                  role="tab"
                  aria-selected={tab.name === active?.name}
                  className={cn(
                    'h-full shrink-0 rounded-none border-b-2 px-2.5 text-sm',
                    selected ? 'border-primary font-medium text-foreground' : 'border-transparent font-normal text-muted-foreground hover:text-foreground',
                )}
                onClick={() => selectTab(tab.name)}
              >
                {runner.labels.tab(tab.name)}
              </Button>
            )
          })}
        </div>
        )}
        <div className="flex shrink-0 items-center gap-0.5">
          {trailing}
          <ToolbarButton
            label={toggleLabel}
            icon={collapsed ? <ChevronDownIcon className="size-4" /> : <ChevronUpIcon className="size-4" />}
            onClick={() => setCollapsed(!collapsed)}
          />
        </div>
      </div>
      {taskHost ? <div ref={taskHost} data-testid="editor-ribbon-task" hidden={!taskActive} /> : null}
      {collapsed || taskActive ? null : (
        <div ref={row} role="toolbar" aria-label={runner.labels.formatting} className="flex h-toolbar items-center gap-0.5 overflow-hidden bg-background px-3">
          <div role="group" aria-label={runner.labels.quickAccess} className="flex shrink-0 items-center gap-0.5">
            {quick.map(({ command, Glyph }) => (
              <ToolbarButton key={command.id} label={runner.collab && (command.id === 'edit.undo' || command.id === 'edit.redo') ? runner.labels.undoShared : runner.labels.command(command.id, command.label)} shortcut={shortcutLabel(command, apple)} icon={<Glyph className="size-4" />} disabled={isBlocked(command, runner.readOnly, runner.collab) || (runner.collab && (command.id === 'edit.undo' || command.id === 'edit.redo')) || (command.id === 'edit.undo' && !state.canUndo) || (command.id === 'edit.redo' && !state.canRedo)} onClick={execute(runner, command)} />
            ))}
          </div>
          <ToolbarDivider className="mx-1.5" />
          {showExtra ? (
            <span className="flex shrink-0 items-center gap-1">
              {extra}
              <ToolbarDivider className="mx-1.5" />
            </span>
          ) : null}
          {shown.map((group, index) => (
            <span key={group.name} className="flex shrink-0 items-center">
              {index > 0 ? <ToolbarDivider className="mx-1.5" /> : null}
              <Group group={group} runner={runner} apple={apple} history={{ undo: state.canUndo, redo: state.canRedo }} />
            </span>
          ))}
          {more.length > 0 ? (
            <span className="flex shrink-0 items-center">
              {shown.length > 0 ? <ToolbarDivider className="mx-1.5" /> : null}
              <Menu trigger={<ToolbarButton label={runner.labels.more} icon={<EllipsisIcon className="size-4" />} />} entries={more} />
            </span>
          ) : null}
        </div>
      )}
    </div>
  )
}
