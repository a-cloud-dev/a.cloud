import { Toaster } from './shadcn/sonner'

export function SnackbarHost() {
  return <Toaster position="bottom-left" mobileOffset={{ bottom: 88 }} />
}
