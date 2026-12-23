/** Address of a page for other people: inside the app, `location` is not the site. */
export function useSiteUrl() {
  const site = useRuntimeConfig().public.siteUrl
  return (path: string) => `${(isApp() && site) || window.location.origin}${path}`
}
