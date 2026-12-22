import { useReducer, useRef } from 'react'
import { FileTextIcon, PackageIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { TextField } from '@/ui/Fields'
import { FilePicker } from '@/ui/FilePicker'
import { TextFileButton } from '@/ui/TextFileButton'

type Props = {
  busy: boolean
  onClose: () => void
  onUpload: (file: File, signature: string) => void
}

type Form = { file: File | null; signature: string }

function merge(form: Form, patch: Partial<Form>): Form {
  return { ...form, ...patch }
}

export function UploadPluginDialog({ busy, onClose, onUpload }: Props) {
  const t = useT()
  const [form, patch] = useReducer(merge, { file: null, signature: '' })
  const picker = useRef<HTMLInputElement>(null)
  const signature = form.signature.trim()

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={t('admin.store.upload')}
      description={t('admin.store.uploadBody')}
      closeLabel={t('admin.store.preview.close')}
      actions={
        <Button
          variant="filled"
          disabled={busy || !form.file || !signature}
          onClick={() => {
            if (form.file && signature) onUpload(form.file, signature)
          }}
        >
          {t('admin.store.install')}
        </Button>
      }
    >
      <div className="flex flex-col gap-3">
        <FilePicker ref={picker} accept=".acpkg" onFiles={(files) => patch({ file: files[0] ?? null })} />
        <div className="flex min-w-0 items-center gap-2">
          <Button variant="outlined" icon={PackageIcon} onClick={() => picker.current?.click()}>
            {t('admin.store.choosePackage')}
          </Button>
          <span className="min-w-0 truncate text-sm text-muted-foreground">{form.file?.name}</span>
        </div>
        <TextField
          label={t('admin.store.signature')}
          value={form.signature}
          onChange={(event) => patch({ signature: event.target.value })}
        />
        <div>
          <TextFileButton
            icon={FileTextIcon}
            label={t('admin.store.chooseSignature')}
            accept=".sig"
            onText={(text) => patch({ signature: text.trim() })}
          />
        </div>
      </div>
    </Dialog>
  )
}
