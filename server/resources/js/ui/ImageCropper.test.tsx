import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import { CropArea, ImageCropper, type ImageCropperProps } from './ImageCropper'

const nothing = () => undefined
const props: ImageCropperProps = { picture: null, labels: { title: 'Adjust', move: 'Move the picture', zoom: 'Zoom', cancel: 'Cancel', apply: 'Use it' }, onCancel: nothing, onDone: nothing, onFailed: nothing }

test('shows nothing without a picture', () => {
  expect(renderToStaticMarkup(<ImageCropper {...props} />)).toBe('')
})

test('fills the frame with the shorter side of the picture and can be moved with the keyboard', () => {
  const html = renderToStaticMarkup(<CropArea {...props} opened={{ source: new Blob(), url: 'data:,', width: 800, height: 400 }} />)
  expect(html).toContain('width:560px;height:280px')
  expect(html).toMatch(/tabindex="0" aria-label="Move the picture"/i)
  expect(html).toContain('rounded-full')
  expect(renderToStaticMarkup(<CropArea {...props} shape="square" opened={{ source: new Blob(), url: 'data:,', width: 10, height: 10 }} />)).not.toContain('rounded-full bg-muted')
})
