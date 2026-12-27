import type { ComponentType, ReactNode } from 'react'
import { readyView } from './readyView'
import { Skeleton } from './Skeleton'

export const lazyView = <P extends object>(
  load: () => Promise<ComponentType<P>>,
  fallback: ReactNode = <div className="p-6"><Skeleton rows={6} /></div>,
): ComponentType<P> => readyView(load, fallback).View
