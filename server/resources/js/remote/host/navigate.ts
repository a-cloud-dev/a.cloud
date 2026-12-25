import { router } from '@inertiajs/react'
import type { Errors, GuestMessage } from '@a-cloud/ui/protocol'
import { asOwnVisit } from '@/ui/hooks/ownVisits'

export const headers = (files: string[] | undefined): Record<string, string> => (files?.length ? { 'X-Plugin-Files': files.join(',') } : {})

export const navigate = (url: string, { method, data, only, files, background }: Extract<GuestMessage, { t: 'visit' }>): Promise<Errors> =>
  new Promise((resolve) => {
    let errors: Errors = {}
    asOwnVisit(() => router.visit(url, {
      method,
      data,
      headers: headers(files),
      only: only ? [...only.map((name) => `data.${name}`), 'errors'] : [],
      async: background ?? false,
      showProgress: !background,
      preserveState: true,
      preserveScroll: true,
      onError: (failures) => {
        errors = failures
      },
      onNetworkError: () => {
        errors = { visit: 'failed 0' }
      },
      onHttpException: ({ status }) => {
        errors = { visit: `failed ${status}` }
      },
      onFinish: () => resolve(errors),
    }))
  })
