import { expect, test } from 'vitest'
import { deviceName } from './devices'

test('devices are named by browser and system', () => {
  const chrome = 'AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36'
  expect(deviceName('Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0')).toBe(
    'Firefox on Linux',
  )
  expect(deviceName(`Mozilla/5.0 (Windows NT 10.0; Win64; x64) ${chrome} Edg/143.0.0.0`)).toBe(
    'Edge on Windows',
  )
  expect(deviceName(`Mozilla/5.0 (Linux; Android 16; Pixel 10) ${chrome}`)).toBe('Chrome on Android')
  expect(
    deviceName(
      'Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) AppleWebKit/605.1.15 Version/19.0 Mobile/15E148 Safari/604.1',
    ),
  ).toBe('Safari on iPhone')
  expect(deviceName('')).toBe('Unknown device')
})
