import { For, Show } from 'solid-js'
import type { Mode, Theme } from '~/api/types'
import { Choice } from '~/components/ui/choice'
import { SwitchRow } from '~/components/ui/switch'
import { changeLook, look } from '~/lib/session'
import { Group } from './parts'
import { ThemeSample } from './theme-sample'

const themes: readonly { value: Theme; label: string; description: string }[] = [
  { value: 'default', label: 'Default', description: 'Quiet and clear, with the map as a diagram.' },
  { value: 'atlas', label: 'Atlas', description: 'A dark, painted world. Fog hides what is not described.' },
  { value: 'cyberpunk', label: 'Cyberpunk', description: 'A neon city in the rain, built from your files.' },
]

const modes: readonly { value: Mode; label: string }[] = [
  { value: 'system', label: 'Follow the system' },
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
]

export function LookSettings() {
  return (
    <>
      <Group title="Theme" description="It changes the whole app, and the maps most of all.">
        <fieldset class="grid gap-x-5 gap-y-7 sm:grid-cols-3">
          <legend class="sr-only">Theme</legend>
          <For each={themes}>
            {(theme) => (
              <label class="group relative cursor-pointer">
                <input
                  type="radio"
                  name="theme"
                  class="peer absolute inset-0 z-10 size-full cursor-pointer appearance-none outline-none"
                  value={theme.value}
                  checked={look().theme === theme.value}
                  onChange={() => void changeLook({ theme: theme.value })}
                />
                <span class="block overflow-hidden rounded-lg border outline-offset-3 outline-mark peer-checked:outline-2 peer-focus-visible:outline-4">
                  <ThemeSample theme={theme.value} />
                </span>
                <span class="mt-3 block text-sm font-medium">{theme.label}</span>
                <span class="block text-[0.8125rem] text-muted">{theme.description}</span>
              </label>
            )}
          </For>
        </fieldset>
      </Group>
      <Show when={look().theme === 'default'}>
        <Group title="Light or dark" description="For the default theme. The other two are always dark.">
          <Choice
            label="Light or dark"
            value={look().mode}
            options={modes}
            onChange={(mode) => void changeLook({ mode })}
          />
        </Group>
      </Show>
      <Group title="Movement">
        <SwitchRow
          class="py-0"
          label="Weather and traffic on maps"
          description="Drifting fog, rain and moving lights. Without them a map stands still and needs less power."
          checked={look().ambience}
          onChange={(ambience) => void changeLook({ ambience })}
        />
      </Group>
    </>
  )
}
