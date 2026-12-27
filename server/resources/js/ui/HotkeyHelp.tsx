import { useT } from '@/i18n'
import { Dialog } from './Dialog'
import { display, useHotkeyList, type Hotkey } from './hotkeys'
import { isApplePlatform } from './dom/platform'

export function HotkeyHelp({ onClose }: { onClose: () => void }) {
  const t = useT()
  const hotkeys = useHotkeyList()
  const mac = isApplePlatform()
  const isFirst = ({ group, label }: Hotkey, at: number, all: readonly Hotkey[]) => all.findIndex((other) => other.group === group && other.label === label) === at
  const keysOf = ({ group, label }: Hotkey) => [...new Set(hotkeys.filter((other) => other.group === group && other.label === label).map(({ keys }) => display(keys, mac)))]
  const groups = hotkeys.filter(isFirst).reduce((found, hotkey) => found.set(hotkey.group, [...(found.get(hotkey.group) ?? []), hotkey]), new Map<string, Hotkey[]>())
  return (
    <Dialog onClose={onClose} title={t('shell.hotkeys.title')} cross="close" width={480}>
      <div className="flex flex-col gap-4">
        {[...groups].map(([group, entries]) => (
          <section key={group} aria-label={group}>
            <h3 className="pb-1 text-xs font-medium text-muted-foreground">{group}</h3>
            <ul className="divide-y divide-border">
              {entries.map((hotkey) => (
                <li key={hotkey.id} className="flex h-row items-center justify-between gap-4 text-sm">
                  <span className="truncate">{hotkey.label}</span>
                  <span className="flex shrink-0 gap-1">
                    {keysOf(hotkey).map((keys) => <kbd key={keys} className="rounded-sm border border-border bg-muted px-1.5 py-0.5 font-sans text-xs text-muted-foreground">{keys}</kbd>)}
                  </span>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </Dialog>
  )
}
