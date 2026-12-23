const TOASTER = '[data-sonner-toaster], [data-slot="notices"]'

type Outside = { target: EventTarget | null; preventDefault: () => void }

export function keepOpenOnToast(event: Outside) {
  if (event.target instanceof Element && event.target.closest(TOASTER)) event.preventDefault()
}
