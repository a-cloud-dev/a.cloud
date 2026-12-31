import type { ComponentProps } from 'react'
import { lazyView } from '@/ui/lazyView'
import type { UserDialogs as Dialogs } from './UserDialogs'

const Opened = lazyView(() => import('./UserDialogs').then((module) => module.UserDialogs), null)

export function UserDialogs(props: ComponentProps<typeof Dialogs>) {
  return props.dialog.kind === 'none' ? null : <Opened {...props} />
}
