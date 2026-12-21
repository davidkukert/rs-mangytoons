<script setup lang="ts">
import { CREATE_WORK, SET_COVER } from '~/graphql/operations'
import type { WorkFormPayload } from '~/components/WorkForm.vue'

useHead({ title: 'Nova obra — Mangytoons Admin' })
useTrail(() => [{ label: 'Nova obra' }])
const api = useApi()
const toast = useToast()
const { can } = useSession()
const { upload } = useUpload()
const busy = ref(false)
const error = ref<unknown>(null)

async function create(p: WorkFormPayload) {
  busy.value = true
  error.value = null
  try {
    const d = await api.request<{ createWork: { id: string } }>(CREATE_WORK, { i: p.input })
    if (p.cover) {
      try {
        await upload(SET_COVER, { w: d.createWork.id, f: null }, [{ path: 'variables.f', file: p.cover, name: p.cover.name }])
      }
      catch (e) {
        toast.error(new Error(`Obra criada, mas a capa não foi enviada: ${errorMessage(e)}`))
      }
    }
    toast.ok('Obra criada como rascunho.')
    await navigateTo(`/obras/${d.createWork.id}`)
  }
  catch (e) {
    error.value = e
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <div>
    <h1>Nova obra</h1>
    <WorkForm
      :busy="busy"
      :error="error"
      :cover-editable="can('media.upload')"
      submit-label="Criar rascunho"
      @submit="create"
    />
  </div>
</template>
