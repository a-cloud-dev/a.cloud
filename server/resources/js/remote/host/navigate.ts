import { router } from '@inertiajs/react'
import type { Errors, GuestMessage } from '@a-cloud/ui/protocol'
import { asOwnVisit } from '@/ui/dom/ownVisits'
import { sayFileIsMade } from './fileNotice.ts'
import type { Give } from './gifts.ts'
import { fileAddress, filesOf } from './pageFiles.ts'

export const headers = (files: string[] | undefined): Record<string, string> => (files?.length ? { 'X-Plugin-Files': files.join(',') } : {})

export const navigate = (url: string, { method, data, only, files, background, download }: Extract<GuestMessage, { t: 'visit' }>, mark: Record<string, string>, asked?: () => Give): Promise<Errors> =>
  new Promise((resolve) => {
    const give = download === undefined ? undefined : asked?.()
    let errors: Errors = download === undefined ? {} : { download: 'missing' }
    const quiet = download === undefined ? undefined : sayFileIsMade()
    asOwnVisit(() => router.visit(url, {
      method,
      data,
      headers: { ...headers(files), ...mark },
      only: only ? [...only.map((name) => `data.${name}`), 'errors', ...(download === undefined ? [] : ['files'])] : [],
      async: background ?? false,
      showProgress: !background,
      preserveState: true,
      preserveScroll: true,
      preserveUrl: download !== undefined,
      onSuccess: ({ props }) => {
        if ('unopened' in props) errors = { visit: 'failed 404' }
        else if (give) errors = give(fileAddress(filesOf(props.files), download))
      },
      onError: (failures) => {
        errors = failures
      },
      onNetworkError: () => {
        errors = { visit: 'failed 0' }
      },
      onHttpException: ({ status }) => {
        errors = { visit: `failed ${status}` }
      },
      onFinish: () => {
        quiet?.()
        resolve(errors)
      },
    }))
  })
