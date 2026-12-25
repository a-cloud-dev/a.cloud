import { PaperclipIcon, XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from './Button'
import { Icon } from './Icon'
import { ProgressBar } from './ProgressBar'
import { isPending, type UploadItem } from './useFieldUploads'

type Props = { items: readonly UploadItem[]; remove: (key: number) => void }

export function UploadRows({ items, remove }: Props) {
  const t = useT()
  return items.map((item) => (
    <div key={item.key} data-slot="upload-row" className="flex w-full items-center gap-2 text-sm">
      <Icon icon={PaperclipIcon} size={16} />
      <span className="min-w-0 flex-1 truncate">{item.name}</span>
      {item.failed !== undefined ? <span role="alert" className="text-destructive">{item.failed}</span> : null}
      {isPending(item) ? <ProgressBar className="w-32" value={item.percent / 100} label={item.name} /> : null}
      <IconButton small icon={XIcon} label={t('plugin.upload.remove', { name: item.name })} onClick={() => remove(item.key)} />
    </div>
  ))
}
