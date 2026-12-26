import type { Errors, FormDataType, Page } from '@inertiajs/core'
import { useForm } from '@inertiajs/react'
import { notify, notifyError } from '../dom/snackbar'

type Settings<D extends FormDataType<D>> = {
  start: D
  address: string
  saved: string
  request?: (draft: D) => object
  settled?: (draft: D, page: Page) => D
  refused?: (errors: Errors) => string
}

export function useSettingsForm<D extends FormDataType<D>>({ start, address, saved, request, settled, refused }: Settings<D>) {
  const form = useForm<D>(start)
  const patch = (next: Partial<D>) => form.setData((draft) => ({ ...draft, ...next }))
  const save = () => {
    if (request) form.transform(request)
    form.put(address, {
      preserveScroll: true,
      onSuccess: (page) => {
        if (settled) form.setData((draft) => settled(draft, page))
        notify(saved)
      },
      onError: (errors) => (refused ? notifyError(refused(errors)) : undefined),
    })
  }
  return { ...form, patch, save }
}
