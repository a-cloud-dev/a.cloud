import { use } from 'react'
import { uploadForPlugin } from '@/http/pluginCall'
import { DropArea } from '@/ui/DropArea'
import { DateField } from '@/ui/kit/DateField'
import { formatTimeText, parseTimeText } from '@/ui/kit/dateText'
import { MultiSelectField } from '@/ui/kit/MultiSelectField'
import { SignalPicker } from '@/ui/kit/SignalPicker'
import { TimeField } from '@/ui/kit/TimeField'
import { UploadField } from '@/ui/UploadField'
import { useDraft } from './draft.ts'
import { RemoteMomentPicker } from './moment.tsx'
import { leadOf } from './optionLead.tsx'
import type { PartProps } from './part.ts'
import { InProperty } from './property.ts'
import type { Session } from './session.ts'
import { WindowFoot } from './windowRoom.ts'

function RemoteMultiSelect({ session, node }: PartProps<'MultiSelectField'>) {
  const { id, props, events } = node
  const inProperty = use(InProperty)
  const listens = events.includes('change')
  const [values, change] = useDraft(session, id, props.values, listens)
  const options = props.options.map((option) => ({ id: option.value, label: option.label, lead: leadOf(session, option) }))
  return <MultiSelectField label={props.label} options={options} value={values} onChange={change} onCreate={events.includes('create') ? (name) => void session.emit(id, 'create', name) : undefined} disabled={props.disabled || !listens} hideLabel={inProperty} plain={inProperty} />
}

function RemoteDateField({ session, node }: PartProps<'DateField'>) {
  const { id, props, events } = node
  const inProperty = use(InProperty)
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  return (
    <DateField
      plain={inProperty}
      placeholder={'\u2014'}
      label={props.label}
      value={value === '' ? null : value}
      onChange={(iso) => change(iso ?? '')}
      min={props.min === '' ? undefined : props.min}
      error={props.error}
      disabled={props.disabled || !listens}
    />
  )
}

function RemoteTimeField({ session, node }: PartProps<'TimeField'>) {
  const { id, props, events } = node
  const inProperty = use(InProperty)
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  return (
    <TimeField
      label={props.label}
      hideLabel={inProperty || props.compact}
      value={value === '' ? null : parseTimeText(value)}
      onChange={(minutes) => change(formatTimeText(minutes))}
      onClear={() => change('')}
      error={props.error}
      disabled={props.disabled || !listens}
      clock={props.clock}
    />
  )
}

function RemoteColourField({ session, node }: PartProps<'ColourField'>) {
  const { id, props, events } = node
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  return <SignalPicker label={props.label} value={value} options={props.options} disabled={props.disabled || !listens} onChange={change} />
}

const uploads = (session: Session) => (file: File, onProgress: Parameters<typeof uploadForPlugin>[2]) => session.uploads.track(uploadForPlugin(session.plugin.id, file, onProgress))

function RemoteDropArea({ session, node }: PartProps<'DropArea'>) {
  const drop = node.events.includes('drop')
  return (
    <DropArea
      label={node.props.label}
      accept={node.props.accept}
      disabled={node.props.disabled || !drop}
      upload={uploads(session)}
      onDrop={(files) => {
        if (drop) session.emit(node.id, 'drop', files)
      }}
    />
  )
}

function RemoteFileField({ session, node }: PartProps<'FileField'>) {
  const foot = use(WindowFoot)
  return (
    <UploadField
      foot={foot}
      label={node.props.label}
      accept={node.props.accept}
      multiple={node.props.multiple}
      disabled={node.props.disabled}
      error={node.props.error}
      upload={uploads(session)}
      onChange={(files) => {
        if (node.events.includes('change')) session.emit(node.id, 'change', files)
      }}
    />
  )
}

export function RemotePicker({ session, node }: PartProps<'ColourField' | 'DateField' | 'DropArea' | 'FileField' | 'MomentPicker' | 'MultiSelectField' | 'TimeField'>) {
  switch (node.type) {
    case 'ColourField':
      return <RemoteColourField session={session} node={node} />
    case 'DateField':
      return <RemoteDateField session={session} node={node} />
    case 'DropArea':
      return <RemoteDropArea session={session} node={node} />
    case 'FileField':
      return <RemoteFileField session={session} node={node} />
    case 'MomentPicker':
      return <RemoteMomentPicker session={session} node={node} />
    case 'MultiSelectField':
      return <RemoteMultiSelect session={session} node={node} />
    case 'TimeField':
      return <RemoteTimeField session={session} node={node} />
  }
}
