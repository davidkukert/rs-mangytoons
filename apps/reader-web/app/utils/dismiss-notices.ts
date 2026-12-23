import { isApp, native } from './native'

/**
 * Takes away from the phone, or from the browser, the push messages already
 * seen here: the ones that open these pages, or all of them.
 */
export async function dismissNotices(paths?: string[]): Promise<void> {
  try {
    if (isApp()) {
      await native('clearNotices', { paths })
      return
    }
    const worker = await navigator.serviceWorker?.getRegistration()
    for (const n of await worker?.getNotifications() ?? []) {
      if (!paths || paths.includes(n.tag)) n.close()
    }
  }
  catch { /* they stay until the person takes them away */ }
}
