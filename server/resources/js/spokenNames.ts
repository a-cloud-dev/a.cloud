import { router } from '@inertiajs/react'
import { getLocale, watchLocale } from '@/i18n/locale'

const NAMED = ['installedApps', 'plugin', 'openers', 'notifications']

export function watchNames(): () => void {
  let named: string | undefined
  let isSignedIn = false
  const agree = () => {
    const spoken = getLocale()
    if (named === undefined || named === spoken || !isSignedIn) return
    named = spoken
    router.reload({ only: NAMED })
  }
  router.on('navigate', ({ detail: { page } }) => {
    isSignedIn = Boolean(page.props.me)
    named ??= page.props.language
    agree()
  })
  return watchLocale(agree)
}
