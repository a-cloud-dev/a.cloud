import '../css/app.css'
import { createRoot } from 'react-dom/client'
import { App, router } from '@inertiajs/react'
import { Arrivals } from '@/features/shell/Arrivals'
import { setLocale } from '@/i18n'
import type { NotificationItem } from '@/types/api'
import { useNews } from '@/features/shell/useNews'
import { PageMain } from '@/ui/PageMain'

document.documentElement.dataset.theme = 'light'
setLocale('en')

const feed = (items: NotificationItem[]) => ({ unread: items.filter((item) => !item.read).length, items })

const count = () => {
  document.documentElement.dataset.heard = String(Number(document.documentElement.dataset.heard ?? 0) + 1)
}

const listener = location.search === '?news' ? 'me' : ''

function Screen() {
  useNews(listener, count)
  return (
    <div className="flex h-screen flex-col bg-background text-foreground">
      <PageMain>
        <h1 className="p-4 text-lg font-medium">Harbour plan</h1>
      </PageMain>
      <Arrivals />
    </div>
  )
}

Object.assign(window, { arrive: (items: NotificationItem[]) => router.replaceProp('notifications', feed(items)) })

const root = document.getElementById('app')
if (root)
  createRoot(root).render(
    <App initialPage={{ component: 'Screen', props: { errors: {}, me: { id: 1 }, installedApps: [], notifications: feed([]) }, url: '/arrivals.html', version: null, flash: {}, rememberedState: {}, rescuedProps: [] }} initialComponent={Screen} resolveComponent={() => Screen} />,
  )
