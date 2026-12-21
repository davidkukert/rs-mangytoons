<script setup lang="ts">
import { CREATE_WORK } from '~/graphql/operations'

useHead({ title: 'Nova obra — Mangytoons Admin' })
const api = useApi()
const toast = useToast()
const busy = ref(false)
const error = ref<unknown>(null)

async function create(input: Record<string, unknown>) {
  busy.value = true
  error.value = null
  try {
    const d = await api.request<{ createWork: { id: string } }>(CREATE_WORK, { i: input })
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
    <p><NuxtLink to="/obras">← Obras</NuxtLink></p>
    <h1>Nova obra</h1>
    <section class="card">
      <WorkForm
        :busy="busy"
        :error="error"
        submit-label="Criar rascunho"
        @submit="create"
      />
    </section>
  </div>
</template>
