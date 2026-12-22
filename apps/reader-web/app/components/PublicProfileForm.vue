<script setup lang="ts">
import { SAVE_PROFILE } from '~/graphql/operations'
import type { MyProfile } from '~/graphql/types'

/** The reader's public page: off until they turn it on, with only what they choose. */
const props = defineProps<{ profile: MyProfile }>()
const emit = defineEmits<{ saved: [MyProfile] }>()

const api = useApi()
const toast = useUiToast()
const MAX = 300
const pick = (p: MyProfile) => ({ isPublic: p.isPublic, bio: p.bio, showLists: p.showLists, showSince: p.showSince })
const form = reactive(pick(props.profile))
watch(() => props.profile, p => Object.assign(form, pick(p)))
const changed = computed(() => JSON.stringify(form) !== JSON.stringify(pick(props.profile)))

const saving = ref(false)
const error = ref('')
async function save() {
  if (saving.value) return
  saving.value = true
  error.value = ''
  try {
    const { saveProfile: p } = await api.request<{ saveProfile: MyProfile }>(SAVE_PROFILE, { i: { ...form } })
    emit('saved', p)
    toast.push({ title: p.state === 'IN_REVIEW' ? 'Perfil salvo e em análise' : 'Perfil salvo', tone: 'ok' })
  }
  catch (e) {
    error.value = (e as { code?: string }).code === 'FORBIDDEN' ? 'Você está sem publicar por decisão da moderação. Ainda pode desligar a página.' : errorMessage(e)
  }
  finally {
    saving.value = false
  }
}
</script>

<template>
  <form
    class="form"
    novalidate
    @submit.prevent="save"
  >
    <p class="muted small">
      Uma página com seu nome de exibição e o que você escolher abaixo. Seu e-mail, seu nome de usuário e o que você lê nunca aparecem.
    </p>
    <p
      v-if="PROFILE_STATE_HELP[profile.state]"
      class="notice"
    >
      {{ PROFILE_STATE_HELP[profile.state] }}
    </p>
    <label class="check">
      <input
        v-model="form.isPublic"
        type="checkbox"
      > Ter um perfil público
    </label>
    <UiField
      id="bio"
      label="Sobre você (opcional)"
      :hint="`Até ${MAX} caracteres.`"
    >
      <UiTextarea
        v-model="form.bio"
        rows="3"
        :maxlength="MAX"
      />
    </UiField>
    <label class="check">
      <input
        v-model="form.showLists"
        type="checkbox"
      > Mostrar minhas listas públicas
    </label>
    <label class="check">
      <input
        v-model="form.showSince"
        type="checkbox"
      > Mostrar desde quando leio aqui
    </label>
    <p
      v-if="error"
      class="field-error"
      role="alert"
    >
      {{ error }}
    </p>
    <div class="buttons">
      <UiButton
        type="submit"
        :disabled="!changed"
        :loading="saving"
      >
        Salvar perfil
      </UiButton>
      <UiButton
        v-if="profile.id && profile.isPublic"
        variant="ghost"
        :to="`/pessoas/${profile.id}`"
      >
        Ver minha página
      </UiButton>
    </div>
  </form>
</template>

<style scoped>
.form {
  display: grid;
  gap: var(--space-4);
}

.form p,
.form .field {
  margin: 0;
}

.muted {
  color: var(--muted);
  font-size: var(--text-sm);
}

.notice {
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.check {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
