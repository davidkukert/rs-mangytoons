import { CHECK_ORDER } from '~/graphql/operations'
import type { Order } from '~/graphql/types'

/** The purchase in `?pedido=`, when coming back from the page to pay. */
export function useOrderCheck(settled: () => Promise<unknown>) {
  const api = useApi()
  const route = useRoute()
  const toast = useUiToast()
  const { signedIn } = useSession()
  const id = computed(() => (typeof route.query.pedido === 'string' ? route.query.pedido : null))
  const order = ref<Order | null>(null)
  const waiting = ref(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  /** A Pix takes some seconds: asks for a while, then leaves it to the person. */
  async function check(left = 0) {
    clearTimeout(timer)
    if (!id.value || !signedIn.value) return
    waiting.value = true
    try {
      order.value = (await api.request<{ checkOrder: Order }>(CHECK_ORDER, { id: id.value })).checkOrder
    }
    catch (e) {
      if (!left) toast.push({ title: 'Não foi possível conferir o pagamento', description: errorMessage(e), tone: 'danger' })
    }
    if (order.value?.status === 'OPEN' && left) {
      timer = setTimeout(() => void check(left - 1), 4000)
      return
    }
    waiting.value = false
    if (order.value && order.value.status !== 'OPEN') await settled()
  }
  watch([id, signedIn], () => void check(20), { immediate: true })
  onBeforeUnmount(() => clearTimeout(timer))
  return { order, waiting, check }
}
