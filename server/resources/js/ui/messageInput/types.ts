export type TriggerItem = { id: string; label: string; detail?: string; avatar?: string }

export type Trigger = { char: string; label: string; emptyText: string; items: readonly TriggerItem[] }

export type InputContext = { icon: 'reply' | 'edit'; text: string; detail?: string; clearLabel: string }

export type InputAttachment = { id: string; name: string; detail?: string; removeLabel: string; onRemove: () => void }

export type InputProgress = { state: 'running' | 'failed'; text: string; retryLabel: string; cancelLabel: string; onRetry: () => void; onCancel: () => void }

export type InputTool =
  | { kind: 'files'; label: string; uploadLabel: string; entries?: readonly { id: string; label: string; icon?: 'folder'; onSelect: () => void }[]; disabled?: boolean }
  | { kind: 'emoji'; label: string }

export type MessageInputProps = {
  label: string
  placeholder?: string
  value?: string
  disabled?: boolean
  onSubmit: (text: string) => Promise<boolean>
  onTyping?: () => void
  onCancel?: () => void
  onFiles?: (files: File[]) => void
  context?: InputContext | null
  triggers?: readonly Trigger[]
  attachments?: readonly InputAttachment[]
  progress?: InputProgress | null
  toolbar?: readonly InputTool[]
  texts: { send: string; failed: string }
}
