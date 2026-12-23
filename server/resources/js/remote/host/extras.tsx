import { useSyncExternalStore } from 'react'
import type { ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { uploadForPlugin } from '@/http/pluginCall'
import { Button } from '@/ui/Button'
import { useRegisterHotkeys } from '@/ui/hooks/hotkeys'
import { Popover } from '@/ui/Popover'
import { Seen } from '@/ui/Seen'
import { UploadField } from '@/ui/UploadField'
import { DropArea } from '@/ui/DropArea'
import { filesAddress } from './files.tsx'
import { fileAddress, type Session } from './session.ts'

type Extra = Extract<TreeNode, { type: 'DropArea' | 'FileField' | 'Image' | 'FileLink' | 'WhenVisible' | 'Hotkey' | 'Popover' }>

type Props = { session: Session; id: number; node: Extra; children: ReactNode }

function RemoteHotkey({ session, id, keys, label }: { session: Session; id: number; keys: string; label: string }) {
  useRegisterHotkeys([{ id: `plugin:${session.plugin.id}:${id}`, keys, label, group: session.plugin.name, global: keys.startsWith('mod+'), run: () => void session.emit(id, 'press', null) }])
  return null
}

export function RemoteExtra({ session, id, node, children }: Props): ReactNode {
  const t = useT()
  const files = useSyncExternalStore(session.subscribe, session.pageFiles)
  const emit = (name: string, detail: Parameters<Session['emit']>[2]) => {
    if (node.events.includes(name)) session.emit(id, name, detail)
  }

  switch (node.type) {
    case 'DropArea':
      return (
        <DropArea
          label={node.props.label}
          accept={node.props.accept}
          disabled={node.props.disabled || !node.events.includes('drop')}
          texts={{ failed: t('upload.failed'), refused: t('plugin.upload.refused'), remove: (name) => t('plugin.upload.remove', { name }) }}
          upload={(file, onProgress) => session.uploads.track(uploadForPlugin(session.plugin.id, file, onProgress))}
          onDrop={(files) => emit('drop', files)}
        />
      )
    case 'FileField':
      return (
        <UploadField
          label={node.props.label}
          accept={node.props.accept}
          multiple={node.props.multiple}
          disabled={node.props.disabled}
          error={node.props.error}
          texts={{
            choose: t(node.props.multiple ? 'plugin.upload.chooseMany' : 'plugin.upload.choose'),
            failed: t('upload.failed'),
            remove: (name) => t('plugin.upload.remove', { name }),
          }}
          upload={(file, onProgress) => session.uploads.track(uploadForPlugin(session.plugin.id, file, onProgress))}
          onChange={(files) => emit('change', files)}
        />
      )
    case 'Image': {
      const source = fileAddress(files, node.props.file)
      return source ? <img src={source} alt={node.props.alt} loading="lazy" className="max-w-full self-start rounded-md" /> : null
    }
    case 'FileLink': {
      if (node.props.node !== undefined) {
        return (
          <Button variant="text" className="self-start" href={filesAddress(node.props.node, node.props.name ?? '')}>
            {node.props.label}
          </Button>
        )
      }
      const source = fileAddress(files, node.props.file)
      return source ? (
        <Button variant="text" className="self-start" href={source} download>
          {node.props.label}
        </Button>
      ) : null
    }
    case 'WhenVisible':
      return <Seen onSeen={() => emit('visible', null)}>{children}</Seen>
    case 'Hotkey':
      return <RemoteHotkey session={session} id={id} keys={node.props.keys} label={node.props.label} />
    case 'Popover':
      return (
        <Popover
          label={node.props.label}
          size="menu"
          trigger={<Button variant="outlined">{node.props.label}</Button>}
          onOpenChange={(open) => {
            if (!open) emit('close', null)
          }}
        >
          <div className="flex min-w-0 flex-col gap-3">{children}</div>
        </Popover>
      )
  }
}
