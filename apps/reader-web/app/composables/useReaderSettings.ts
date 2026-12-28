import { clampZoom, parseSettings, type ReaderSettings } from '~/utils/reader'

const KEY = 'mt.reader'

/** Viewer preferences persisted in this browser. */
export function useReaderSettings() {
  const settings = useState<ReaderSettings>('reader-settings', () => parseSettings(import.meta.client ? localStorage.getItem(KEY) : null))
  watch(settings, (s) => {
    s.zoom = clampZoom(s.zoom)
    localStorage.setItem(KEY, JSON.stringify(s))
  }, { deep: true })
  return settings
}
