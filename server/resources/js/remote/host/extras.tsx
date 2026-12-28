import { use, type ReactNode } from 'react'
import { uploadForPlugin } from '@/http/pluginCall'
import { Button } from '@/ui/Button'
import { useRegisterHotkeys } from '@/ui/hotkeys'
import { Popover } from '@/ui/Popover'
import { Seen } from '@/ui/Seen'
import { UploadField } from '@/ui/UploadField'
import { DropArea } from '@/ui/DropArea'
import { filesAddress } from './filesAddress.ts'
import { RemoteNameField } from './lateParts.ts'
import { RemoteAccess, RemoteReactions } from './lazyParts.tsx'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress, type Session } from './session.ts'
import { WindowFoot } from './windowRoom.ts'

type Extra = 'Access' | 'Reactions' | 'NameField' | 'DropArea' | 'FileField' | 'Image' | 'FileLink' | 'WhenVisible' | 'Hotkey' | 'Popover'

function RemoteHotkey({ session, node }: PartProps<'Hotkey'>) {
  const { keys, label, group } = node.props
  const press = sends(session, node)('press') ?? null
  const { name, id } = session.plugin
  useRegisterHotkeys([{ id: `plugin:${id}:${node.id}`, keys, label, group: group === undefined ? name : `${name}: ${group}`, global: press !== null && keys.startsWith('mod+') && !keys.endsWith('+z'), run: press }])
  return null
}

export function RemoteExtra({ session, node, children }: PartProps<Extra>): ReactNode {
  const files = usePageFiles(session)
  const foot = use(WindowFoot)
  const emit = (name: string, detail: Parameters<Session['emit']>[2]) => {
    if (node.events.includes(name)) session.emit(node.id, name, detail)
  }

  switch (node.type) {
    case 'Access':
      return <RemoteAccess session={session} node={node} />
    case 'Reactions':
      return <RemoteReactions session={session} node={node} />
    case 'NameField':
      return <RemoteNameField session={session} node={node} />
    case 'DropArea':
      return (
        <DropArea
          label={node.props.label}
          accept={node.props.accept}
          disabled={node.props.disabled || !node.events.includes('drop')}
          upload={(file, onProgress) => session.uploads.track(uploadForPlugin(session.plugin.id, file, onProgress))}
          onDrop={(files) => emit('drop', files)}
        />
      )
    case 'FileField':
      return (
        <UploadField
          foot={foot}
          label={node.props.label}
          accept={node.props.accept}
          multiple={node.props.multiple}
          disabled={node.props.disabled}
          error={node.props.error}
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
          <Button variant={node.props.variant ?? 'text'} className="self-start" href={filesAddress(node.props.node, node.props.name ?? '')}>
            {node.props.label}
          </Button>
        )
      }
      const source = fileAddress(files, node.props.file)
      return source ? (
        <Button variant={node.props.variant ?? 'text'} className="self-start" href={source} download>
          {node.props.label}
        </Button>
      ) : null
    }
    case 'WhenVisible':
      return <Seen onSeen={() => emit('visible', null)}>{children}</Seen>
    case 'Hotkey':
      return <RemoteHotkey session={session} node={node} />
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
