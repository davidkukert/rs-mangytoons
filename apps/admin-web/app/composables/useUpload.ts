import { ApiError } from '#web-core/graphql'
import { PING } from '~/graphql/operations'
import { sendMultipart, type UploadItem } from '~/utils/upload'

/** Multipart uploads with a fresh access token for every request. */
export function useUpload() {
  const api = useApi()
  const tokens = useTokens()
  const config = useRuntimeConfig()

  async function upload<T>(query: string, variables: Record<string, unknown>, items: UploadItem[], onProgress?: (loaded: number, total: number) => void): Promise<T> {
    const send = () => sendMultipart<T>({
      url: config.public.apiUrl,
      token: tokens.value?.accessToken ?? null,
      query,
      variables,
      items,
      onProgress,
    })
    await api.request(PING) // renews the token if it is about to expire
    try {
      return await send()
    }
    catch (e) {
      if (e instanceof ApiError && e.reason === 'TOKEN_EXPIRED') {
        await api.request(PING)
        return send()
      }
      throw e
    }
  }

  return { upload }
}
