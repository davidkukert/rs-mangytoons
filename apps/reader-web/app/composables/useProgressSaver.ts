import { UPDATE_PROGRESS } from '~/graphql/operations'
import { ApiError } from '#web-core/graphql'
import { ProgressSaver, type SaveStatus } from '~/utils/progress-saver'

let saver: ProgressSaver | null = null

/** One for the whole app: what was read offline is also sent outside the viewer. */
export function useProgressSaver() {
  const api = useApi()
  const status = useState<SaveStatus>('progress-status', () => 'idle')
  saver ??= new ProgressSaver({
    store: localStorage,
    send: async (u, keepalive) => {
      await api.request(UPDATE_PROGRESS, { i: { ...u, deviceId: useDeviceId() } }, { keepalive })
    },
    isPermanent: e => e instanceof ApiError && !e.isTransient,
    onStatus: (s) => {
      status.value = s
    },
  })
  return { saver, status }
}
