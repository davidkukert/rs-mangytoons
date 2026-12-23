/** Random name of this browser: goes with the reading progress, and with the
 * sign-in, so that the account is warned about new devices. */
export function useDeviceId(): string {
  const KEY = 'mt.device'
  let id = localStorage.getItem(KEY)
  if (!id) {
    id = `web-${crypto.randomUUID().slice(0, 12)}`
    localStorage.setItem(KEY, id)
  }
  return id
}
