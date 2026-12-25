import { notify, notifyError } from './notify'

/** Puts text on the clipboard, which browsers only allow over HTTPS. */
export async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    notify('Copied')
  } catch {
    notifyError('Copying is only possible over HTTPS. Select the text instead.')
  }
}
