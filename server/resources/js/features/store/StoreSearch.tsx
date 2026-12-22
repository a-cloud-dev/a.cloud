import { useRef } from 'react'
import { router, usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { SearchField } from '@/ui/kit/SearchField'

function searched(url: string): string {
  return new URL(url, 'http://local').searchParams.get('q') ?? ''
}

export function StoreSearch() {
  const t = useT()
  const query = searched(usePage().url)
  const field = useRef<HTMLInputElement>(null)
  const submit = () => {
    const text = field.current?.value.trim() ?? ''
    router.get('/store', text === '' ? {} : { q: text })
  }
  return <SearchField key={query} label={t('store.search')} placeholder={t('store.search')} defaultValue={query} inputRef={field} onSubmit={submit} />
}
