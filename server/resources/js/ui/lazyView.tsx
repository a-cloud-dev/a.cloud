import type { ComponentType } from 'react'
import { readyView, type Fallback } from './readyView'
import { Skeleton } from './Skeleton'

export const lazyView = <P extends object>(
  load: () => Promise<ComponentType<P>>,
  fallback: Fallback<P> = <div className="p-6"><Skeleton rows={6} /></div>,
): ComponentType<P> => readyView(load, fallback).View
