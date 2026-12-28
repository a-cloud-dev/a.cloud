import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react'
import { ChevronRightIcon, FolderPlusIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from './Button'
import { Crumbs } from './Crumbs'
import { FileTypeIcon } from './FileTypeIcon'
import { List } from './List'
import { NameField } from './NameField'
import { Skeleton } from './Skeleton'
import { cn } from './cn'
import { RowButton } from './kit/RowButton'

export type BrowsedFolder = { id: number; name: string; mime: string; blocked?: boolean }

type Props = {
  path: readonly { id: number; name: string }[]
  folders: readonly BrowsedFolder[] | null
  onOpen: (id: number) => void
  onCreate?: (name: string) => Promise<string | null>
}

type Said = { of: number | undefined; chosen: number | null; naming: boolean }

export function FolderBrowser({ path, folders, onOpen, onCreate }: Props) {
  const t = useT()
  const here = path[path.length - 1]?.id
  const parent = path[path.length - 2]
  const [said, setSaid] = useState<Said>({ of: here, chosen: null, naming: false })
  const { chosen, naming } = said.of === here ? said : { chosen: null, naming: false }
  const root = useRef<HTMLDivElement>(null)
  const walked = useRef(false)
  const open = (id: number) => {
    walked.current = true
    onOpen(id)
  }
  const press = (id: number) => (event: MouseEvent) => (event.detail === 1 ? setSaid({ of: here, chosen: id, naming }) : open(id))
  const walk = (event: KeyboardEvent) => {
    const row = event.target instanceof HTMLElement ? event.target.dataset.folder : undefined
    if (event.key === 'ArrowRight' && row !== undefined) open(Number(row))
    else if (event.key === 'ArrowLeft' && row !== undefined && parent) open(parent.id)
    else return
    event.preventDefault()
  }
  useEffect(() => {
    if (!walked.current || folders === null) return
    walked.current = false
    const first = root.current?.querySelector<HTMLElement>('[data-folder]:not(:disabled)')
    ;(first ?? root.current)?.focus()
  }, [here, folders])
  return (
    <div ref={root} tabIndex={-1} data-slot="folder-browser" onKeyDown={walk} className="grid gap-2 outline-none">
      <div className="flex min-h-control items-center gap-2">
        <Crumbs label={t('folders.path')} onOpen={() => undefined} items={path.map((step, index) => ({ id: String(step.id), label: step.name, open: index === path.length - 1 ? undefined : () => open(step.id) }))} />
        {onCreate ? (
          <Button variant="text" icon={FolderPlusIcon} disabled={naming || folders === null} onClick={() => setSaid({ of: here, chosen, naming: true })}>
            {t('folders.new')}
          </Button>
        ) : null}
      </div>
      <div className="scroll-thin h-60 overflow-y-auto rounded-md border border-border">
        {folders === null ? (
          <Skeleton className="h-full" />
        ) : (
          <List plain label={t('folders.list')}>
            {naming && onCreate ? (
              <li className="flex min-h-row items-center px-2">
                <NameField
                  creates
                  label={t('folders.name')}
                  initial={t('folders.untitled')}
                  onSave={async (name) => {
                    const refused = await onCreate(name)
                    if (refused === null) walked.current = true
                    return refused
                  }}
                  onCancel={() => setSaid({ of: here, chosen, naming: false })}
                />
              </li>
            ) : null}
            {folders.map((folder) => (
              <li key={folder.id} className={cn('flex min-w-0 items-center gap-1 pr-1', chosen === folder.id && 'bg-selected')}>
                <RowButton
                  data-row-stop={folder.blocked ? undefined : true}
                  data-folder={folder.id}
                  aria-current={chosen === folder.id ? 'true' : undefined}
                  disabled={folder.blocked}
                  onClick={press(folder.id)}
                  className="h-row flex-1 rounded-none px-3 focus-visible:ring-inset disabled:cursor-default disabled:opacity-50"
                >
                  <FileTypeIcon mime={folder.mime} name={folder.name} isDir size={20} />
                  <span className="truncate">{folder.name}</span>
                </RowButton>
                {folder.blocked ? null : <IconButton small icon={ChevronRightIcon} label={t('folders.open', { name: folder.name })} onClick={() => open(folder.id)} />}
              </li>
            ))}
            {folders.length === 0 && !naming ? <li className="p-4 text-sm text-muted-foreground">{t('folders.none')}</li> : null}
          </List>
        )}
      </div>
    </div>
  )
}
