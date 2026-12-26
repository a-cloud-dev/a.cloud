import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'

const SHORTCUTS = [
  ['↑ ↓ ← → / J K', 'shortcuts.move'],
  ['Shift + ↑ ↓', 'shortcuts.extend'],
  ['Space', 'shortcuts.preview'],
  ['Ctrl/⌘ + Space', 'shortcuts.toggle'],
  ['Enter', 'shortcuts.open'],
  ['Ctrl/⌘ + A', 'shortcuts.selectAll'],
  ['Esc', 'shortcuts.clear'],
  ['F2', 'shortcuts.rename'],
  ['S', 'shortcuts.star'],
  ['I', 'shortcuts.details'],
  ['Del', 'shortcuts.trash'],
  ['Ctrl/⌘ + F', 'shortcuts.filter'],
  ['/', 'shortcuts.search'],
  ['?', 'shortcuts.help'],
] as const

export function ShortcutsDialog({ onClose }: { onClose: () => void }) {
  const t = useT()
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())} title={t('shortcuts.title')} width={480} actions={<Button onClick={onClose}>{t('common.close')}</Button>}>
      <dl className="m-0 flex flex-col">
        {SHORTCUTS.map(([keys, label]) => (
          <div key={label} className="flex h-9 items-center justify-between border-b border-border text-sm last:border-b-0">
            <dt className="text-muted-foreground">{t(label)}</dt>
            <dd className="m-0">
              <kbd className="rounded-sm border border-border bg-muted px-2 py-0.5 font-mono text-xs">{keys}</kbd>
            </dd>
          </div>
        ))}
      </dl>
    </Dialog>
  )
}
