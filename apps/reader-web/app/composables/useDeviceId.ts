/** Random per-browser id sent with progress updates (helps debugging sync). */
export function useDeviceId(): string {
  const KEY = 'mt.device'
  let id = localStorage.getItem(KEY)
  if (!id) {
    id = `web-${crypto.randomUUID().slice(0, 12)}`
    localStorage.setItem(KEY, id)
  }
  return id
}
