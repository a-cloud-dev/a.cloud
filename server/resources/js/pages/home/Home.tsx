import type { ComponentProps } from 'react'
import HomeLayout from '@/layouts/HomeLayout'
import { HomePage } from '@/features/home/HomePage'

export default function Home(props: ComponentProps<typeof HomePage>) {
  return <HomePage {...props} />
}

Home.layout = HomeLayout
