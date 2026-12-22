import { useState } from 'react'
import { FileTextIcon, PencilIcon, Trash2Icon } from 'lucide-react'
import { Button } from '@/ui/Button'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Item, List } from '@/ui/List'
import { NameField } from '@/ui/NameField'

export function NameDemo() {
  const [name, setName] = useState('report.pdf')
  const [editing, setEditing] = useState(false)
  const save = (next: string) => {
    if (next === 'taken.pdf') return 'This name is taken'
    setName(next)
    setEditing(false)
    return null
  }
  if (!editing) {
    return (
      <Button variant="text" align="start" icon={PencilIcon} onClick={() => setEditing(true)}>
        {name}
      </Button>
    )
  }
  return <NameField icon={FileTextIcon} label="Name" initial={name} selectTo={name.lastIndexOf('.')} saveLabel="Save" cancelLabel="Cancel" onSave={save} onCancel={() => setEditing(false)} />
}

export function ConfirmDemo() {
  const [files, setFiles] = useState(['notes.txt', 'plan.docx'])
  const [asking, setAsking] = useState<string | null>(null)
  const remove = (file: string) => {
    setFiles(files.filter((other) => other !== file))
    setAsking(null)
  }
  return (
    <List label="Files">
      {files.map((file) => (
        <Item
          key={file}
          title={file}
          trailing={
            <Button compact variant="text" icon={Trash2Icon} onClick={() => setAsking(file)}>
              {`Delete ${file}`}
            </Button>
          }
          below={asking === file ? <InlineConfirm title={`Delete ${file} forever?`} description="This cannot be undone." confirmLabel="Delete" cancelLabel="Cancel" onConfirm={() => remove(file)} onCancel={() => setAsking(null)} /> : null}
        />
      ))}
    </List>
  )
}
