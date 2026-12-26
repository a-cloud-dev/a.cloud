import { Form, Head, Link, router, usePage } from '@inertiajs/react'
import { Suspense, type ReactNode } from 'react'
import type { FileEntry, FolderView, PublicShare as PublicShareData } from '@/types/api'
import { urls } from '@/http/url'
import { useFormat, useT } from '@/i18n'
import { LocaleSelect } from '@/i18n/LocaleSelect'
import { Viewer } from '@/features/viewer'
import { PageTitle } from '@/ui/PageHead'
import { Button, IconLink } from '@/ui/Button'
import { RowButton } from '@/ui/kit'
import { Empty } from '@/ui/Empty'
import { TextField } from '@/ui/Fields'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Icon } from '@/ui/Icon'
import { LogoMark } from '@/ui/Logo'
import { withParams, parseOpen } from './publicUrl'
import { serverError } from '@/i18n/serverErrors'
import { ChevronRightIcon, DownloadIcon, FolderIcon, LockIcon } from 'lucide-react'

type Props = { share: PublicShareData; view: FolderView | null }

function Foot() {
  return (
    <footer className="flex justify-center p-4">
      <Link href="/about" className="text-sm text-muted-foreground underline-offset-2 hover:underline">
        {useT()('about.title')}
      </Link>
    </footer>
  )
}

function Header({ title, owner, children }: { title: string; owner?: string; children?: ReactNode }) {
  const t = useT()
  return (
    <header className="flex h-toolbar items-center gap-3 border-b border-border px-4 md:px-6">
      <LogoMark size={24} />
      <div className="min-w-0 flex-1">
        <PageTitle size="lg" className="truncate">{title}</PageTitle>
        {owner ? <p className="truncate text-xs text-muted-foreground">{t('public.sharedBy', { name: owner })}</p> : null}
      </div>
      {children}
      <LocaleSelect />
    </header>
  )
}

export function PublicShare({ share, view }: Props) {
  const t = useT()
  const format = useFormat()
  const page = usePage()
  const token = new URL(page.url, 'http://local').pathname.split('/')[2] ?? ''
  const openId = parseOpen(page.url)
  const needsPassword = share.needsPassword
  const entry = share.entry
  const folderEntries: readonly FileEntry[] = view?.entries ?? []
  if (needsPassword || !entry) {
    return (
      <div className="flex min-h-dvh flex-col bg-background text-foreground">
        <Head title={entry?.name ?? 'a.cloud'} />
        <Header title={t('public.protected')} />
        <main className="flex flex-1 flex-col items-center gap-4 p-6">
          <div className="mt-12 flex flex-col items-center gap-2 text-center">
            <span className="text-subtle">
              <Icon icon={LockIcon} size={24} />
            </span>
            <p className="text-sm text-muted-foreground">{t('public.protectedBody')}</p>
          </div>
          <Form action={`/s/${token}/unlock`} method="post" className="flex w-full max-w-90 flex-col gap-3" resetOnError>
            {({ errors, processing }) => (
              <>
                <TextField name="password" type="password" label={t('auth.password')} error={serverError(t, errors.password)} autoFocus required />
                <Button type="submit" variant="filled" disabled={processing}>
                  {t('public.unlock')}
                </Button>
              </>
            )}
          </Form>
        </main>
        <Foot />
      </div>
    )
  }
  const rows = entry.isDir ? folderEntries : [entry]
  const viewerItems = rows.filter((row) => !row.isDir)
  return (
    <div className="flex min-h-dvh flex-col bg-background text-foreground">
      <Head title={entry.name} />
      <Header title={entry.name} owner={entry.owner.displayName}>
        {!entry.isDir ? (
          <Button variant="filled" icon={DownloadIcon} href={urls.publicContent(token, entry.id, true)} download>
            {t('files.action.download')}
          </Button>
        ) : null}
      </Header>
      <main className="mx-auto w-full max-w-220 flex-1 px-4 py-3 md:px-6">
        {entry.isDir && view && view.crumbs.length > 1 ? (
          <nav aria-label={t('files.breadcrumbs')} className="mb-2 flex min-h-toolbar flex-wrap items-center text-base">
            {view.crumbs.map((crumb, index) => (
              <span key={crumb.id} className="inline-flex items-center">
                {index > 0 ? <Icon icon={ChevronRightIcon} size={16} /> : null}
                {index === view.crumbs.length - 1 ? (
                  <strong aria-current="page">{crumb.name}</strong>
                ) : (
                  <Link href={index === 0 ? `/s/${token}` : `/s/${token}/folders/${crumb.id}`} className="inline-flex h-8 items-center rounded-md px-2 text-muted-foreground hover:bg-accent">
                    {crumb.name}
                  </Link>
                )}
              </span>
            ))}
          </nav>
        ) : null}
        {rows.length === 0 ? (
          <Empty icon={FolderIcon} title={t('empty.folder.title')} />
        ) : (
          <ul className="p-0">
            {rows.map((row) => {
              const meta = row.isDir ? format.modified(row.modifiedAt) : `${format.modified(row.modifiedAt)} · ${format.bytes(row.size)}`
              const body = (
                <>
                  <FileTypeIcon mime={row.mime} name={row.name} isDir={row.isDir} size={20} />
                  <span className="min-w-0 flex-1 truncate text-sm">{row.name}</span>
                  <span className="text-xs text-muted-foreground">{meta}</span>
                </>
              )
              const rowClass = 'flex h-row min-w-0 flex-1 cursor-pointer items-center gap-3 px-2 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40'
              return (
                <li key={row.id} className="flex items-center border-b border-border">
                  {row.isDir ? (
                    <Link href={`/s/${token}/folders/${row.id}`} className={rowClass}>
                      {body}
                    </Link>
                  ) : (
                    <RowButton className={rowClass} onClick={() => router.replace({ url: withParams(page.url, row.id), preserveScroll: true, preserveState: true })}>
                      {body}
                    </RowButton>
                  )}
                  {row.isDir ? null : <IconLink href={urls.publicContent(token, row.id, true)} icon={DownloadIcon} label={t('files.action.download')} download />}
                </li>
              )
            })}
          </ul>
        )}
      </main>
      <Foot />
      <Suspense fallback={null}>
        {openId ? (
          <Viewer
            items={viewerItems}
            openId={openId}
            contentUrl={(id) => urls.publicContent(token, id)}
            downloadUrl={(id) => urls.publicContent(token, id, true)}
            onNavigate={(id) => router.replace({ url: withParams(page.url, id), preserveScroll: true, preserveState: true })}
            onClose={() => router.replace({ url: withParams(page.url, null), preserveScroll: true, preserveState: true })}
          />
        ) : null}
      </Suspense>
    </div>
  )
}
