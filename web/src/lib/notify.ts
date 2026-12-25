import { toast } from 'solid-sonner'

export const notify = (message: string, undo?: () => void) =>
  void toast(message, undo ? { action: { label: 'Undo', onClick: undo } } : undefined)

export const notifyError = (message: string) => void toast.error(message)
