import { usePage } from '@inertiajs/react'

export const useShowsPosition = (): boolean => usePage().props.me?.showsPosition ?? false
