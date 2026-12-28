import { useEffect } from 'react'
import { toast, Toaster as Sonner, type ToasterProps } from 'sonner'
import { speakThrough } from '../dom/snackbar'
import { useResolvedTheme } from '../theme'

export function Toaster(props: ToasterProps) {
  const theme = useResolvedTheme()
  useEffect(() => speakThrough(toast), [])
  return (
    <Sonner
      theme={theme}
      className="toaster group"
      toastOptions={{ classNames: { toast: 'pointer-events-auto rounded-md border border-border bg-popover text-popover-foreground text-sm shadow-md', actionButton: 'bg-primary text-primary-foreground', cancelButton: 'bg-secondary text-secondary-foreground', description: 'text-muted-foreground' } }}
      {...props}
    />
  )
}
