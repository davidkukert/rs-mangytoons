<script setup lang="ts">
import { CircleCheck, MailCheck } from 'lucide-vue-next'
import { CLAIM_COPYRIGHT, CONFIRM_CLAIM } from '~/graphql/operations'
import { emailProblem } from '~/utils/account'

/**
 * For copyright holders: how it works and the request, without an account.
 * The link of the e-mail comes back here with a code after "#", out of
 * server logs.
 */
useHead({ title: 'Direitos autorais — Mangytoons' })
const api = useApi()
const route = useRoute()

const form = reactive({
  claimant: '',
  email: '',
  role: 'HOLDER',
  holder: '',
  work: typeof route.query.obra === 'string' ? `/obras/${route.query.obra}` : '',
  only: false,
  chapters: '',
  proof: '',
  declares: false,
})
const ROLES = [{ value: 'HOLDER', label: 'Sou titular dos direitos' }, { value: 'REPRESENTATIVE', label: 'Represento o titular' }]
const errors = ref<Record<string, string>>({})
const failure = ref('')
const busy = ref(false)
const sent = ref(false)

function problems(): Record<string, string> {
  const e: Record<string, string> = {}
  if (form.claimant.trim().length < 3) e.claimant = 'Informe o seu nome ou o da empresa.'
  const mail = emailProblem(form.email.trim())
  if (mail) e.email = mail
  if (form.role === 'REPRESENTATIVE' && form.holder.trim().length < 2) e.holder = 'Informe quem é o titular.'
  if (!workSlug(form.work)) e.work = 'Cole o endereço da página da obra neste site.'
  if (form.only && !form.chapters.trim()) e.chapters = 'Informe os números dos capítulos.'
  if (form.proof.trim().length < 20) e.proof = 'Conte qual é a obra original e como podemos conferir (pelo menos 20 letras).'
  if (!form.declares) e.declares = 'Sem esta declaração, não podemos receber o pedido.'
  return e
}
async function show(e: Record<string, string>) {
  errors.value = e
  await nextTick()
  document.querySelector<HTMLElement>('.claim [aria-invalid="true"]')?.focus()
}
async function submit() {
  failure.value = ''
  const e = problems()
  await show(e)
  if (Object.keys(e).length || busy.value) return
  busy.value = true
  try {
    await api.request(CLAIM_COPYRIGHT, { i: {
      claimant: form.claimant,
      email: form.email,
      role: form.role,
      holder: form.holder,
      workSlug: workSlug(form.work),
      chapters: form.only ? form.chapters : '',
      proof: form.proof,
      declares: form.declares,
    } }, { anonymous: true })
    sent.value = true
  }
  catch (err) {
    const { code, fields } = err as { code?: string, fields?: { field: string }[] }
    const field = fields?.[0]?.field
    if (code === 'NOT_FOUND') await show({ work: 'Não achamos esta obra no site. Confira o endereço.' })
    else if (field === 'chapters') await show({ chapters: 'Algum destes capítulos não existe. Escreva assim: 1, 3-5, 7.5' })
    else if (field === 'email') await show({ email: 'Confira o e-mail.' })
    else failure.value = errorMessage(err)
  }
  finally {
    busy.value = false
  }
}

// ----- the link of the e-mail --------------------------------------------------
const token = computed(() => route.hash.startsWith('#confirmar=') ? route.hash.slice('#confirmar='.length) : '')
const confirmed = ref<{ number: number, dueAt: string } | null | undefined>()
watch(token, () => {
  confirmed.value = undefined
  failure.value = ''
})
async function confirm() {
  busy.value = true
  failure.value = ''
  try {
    confirmed.value = (await api.request<{ confirmCopyrightClaim: { number: number, dueAt: string } | null }>(CONFIRM_CLAIM, { t: token.value }, { anonymous: true })).confirmCopyrightClaim
  }
  catch (e) {
    failure.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <article class="prose">
    <p class="eyebrow">
      Mangytoons
    </p>
    <h1>Direitos autorais</h1>

    <section
      v-if="token"
      class="card"
      aria-live="polite"
    >
      <template v-if="confirmed">
        <CircleCheck
          :size="40"
          aria-hidden="true"
        />
        <h2>Recebemos o pedido nº {{ confirmed.number }}</h2>
        <p>Respondemos por e-mail até {{ formatDateTime(confirmed.dueAt) }}. Guarde este número.</p>
      </template>
      <template v-else-if="confirmed === null">
        <h2>Este link não vale mais</h2>
        <p>Ele já foi usado ou venceu. Se você não recebeu o número do pedido, faça um novo.</p>
        <UiButton to="/direitos-autorais">
          Fazer um novo pedido
        </UiButton>
      </template>
      <template v-else>
        <h2>Confirme o seu pedido</h2>
        <p>Falta só este passo para a nossa equipe receber o seu pedido de retirada.</p>
        <p
          v-if="failure"
          class="field-error"
          role="alert"
        >
          {{ failure }}
        </p>
        <UiButton
          variant="primary"
          :loading="busy"
          @click="confirm"
        >
          Confirmar pedido
        </UiButton>
      </template>
    </section>

    <template v-else>
      <p>
        Respeitamos o trabalho de quem cria. Se uma obra sua, ou de quem você
        representa, está neste site sem autorização, peça a retirada aqui. Não é
        preciso ter conta. O pedido vale para a lei brasileira de direitos autorais
        (Lei 9.610/98) e para avisos no formato DMCA.
      </p>
      <h2>Como funciona</h2>
      <ol>
        <li>Você preenche o pedido e confirma o seu e-mail pelo link que enviamos.</li>
        <li>Nossa equipe confere e responde por e-mail em até 5 dias.</li>
        <li>Se o pedido procede, a obra ou os capítulos saem do ar e não voltam sem uma nova decisão, que avisamos a você.</li>
        <li>Quem publicou pode contestar, com provas de que tinha autorização. Não mostramos os seus dados a quem publicou.</li>
      </ol>
      <p>
        Um pedido falso pode gerar responsabilidade para quem o faz. Se você tem
        dúvida, fale com a gente antes:
      </p>
      <SellerContact />

      <section
        class="card claim"
        aria-labelledby="h-pedido"
      >
        <div
          v-if="sent"
          class="sent"
          role="status"
        >
          <MailCheck
            :size="40"
            aria-hidden="true"
          />
          <h2 id="h-pedido">
            Confirme pelo seu e-mail
          </h2>
          <p>
            Enviamos um link para <strong>{{ form.email.trim() }}</strong>. O pedido
            só chega à nossa equipe depois que você o abrir, em até 3 dias. Confira
            também a caixa de spam.
          </p>
          <UiButton @click="sent = false">
            Corrigir o pedido
          </UiButton>
        </div>
        <template v-else>
          <h2 id="h-pedido">
            Pedir a retirada
          </h2>
          <form
            novalidate
            @submit.prevent="submit"
          >
            <UiField
              label="Seu nome ou o da empresa"
              :error="errors.claimant"
            >
              <UiInput
                v-model="form.claimant"
                autocomplete="name"
                maxlength="200"
                aria-required="true"
              />
            </UiField>
            <UiField
              label="Seu e-mail"
              hint="A resposta vai para ele."
              :error="errors.email"
            >
              <UiInput
                v-model="form.email"
                type="email"
                autocomplete="email"
                maxlength="254"
                aria-required="true"
              />
            </UiField>
            <fieldset>
              <legend>Você é</legend>
              <label
                v-for="r in ROLES"
                :key="r.value"
                class="check"
              >
                <input
                  v-model="form.role"
                  type="radio"
                  name="papel"
                  :value="r.value"
                >
                <span>{{ r.label }}</span>
              </label>
            </fieldset>
            <UiField
              v-if="form.role === 'REPRESENTATIVE'"
              label="Quem é o titular"
              :error="errors.holder"
            >
              <UiInput
                v-model="form.holder"
                maxlength="200"
                aria-required="true"
              />
            </UiField>
            <UiField
              label="Endereço da obra neste site"
              hint="Copie da página da obra. Para mais de uma, faça um pedido para cada."
              :error="errors.work"
            >
              <UiInput
                v-model="form.work"
                inputmode="url"
                maxlength="500"
                aria-required="true"
              />
            </UiField>
            <label class="check">
              <input
                v-model="form.only"
                type="checkbox"
              >
              <span>O pedido é só sobre alguns capítulos</span>
            </label>
            <UiField
              v-if="form.only"
              label="Quais capítulos"
              hint="Por exemplo: 1, 3-5, 7.5"
              :error="errors.chapters"
            >
              <UiInput
                v-model="form.chapters"
                maxlength="500"
                aria-required="true"
              />
            </UiField>
            <UiField
              label="A obra original e a prova de que os direitos são seus"
              hint="Título original, onde foi publicada e links em que possamos conferir: registro, contrato, página da editora."
              :error="errors.proof"
            >
              <UiTextarea
                v-model="form.proof"
                rows="6"
                maxlength="4000"
                aria-required="true"
              />
            </UiField>
            <div>
              <label class="check">
                <input
                  v-model="form.declares"
                  type="checkbox"
                  :aria-invalid="!!errors.declares || undefined"
                  :aria-describedby="errors.declares ? 'erro-declaracao' : undefined"
                >
                <span>Declaro, sob as penas da lei, que estas informações são verdadeiras, que sou titular dos direitos ou o represento, e que o uso nesta página não foi autorizado.</span>
              </label>
              <p
                v-if="errors.declares"
                id="erro-declaracao"
                class="field-error"
              >
                {{ errors.declares }}
              </p>
            </div>
            <p class="muted">
              Usamos estes dados só para analisar o pedido e responder. Veja a <NuxtLink to="/termos#privacidade">privacidade</NuxtLink>.
            </p>
            <div
              v-if="failure"
              class="alert alert-error"
              role="alert"
            >
              {{ failure }}
            </div>
            <UiButton
              type="submit"
              variant="primary"
              :loading="busy"
            >
              Enviar pedido
            </UiButton>
          </form>
        </template>
      </section>
    </template>
  </article>
</template>

<style scoped>
.prose {
  max-width: 42rem;
  margin-inline: auto;
  overflow-wrap: anywhere;
}

.prose h1 {
  margin-top: var(--space-1);
  font-size: var(--text-4xl);
}

.prose h2 {
  margin-top: var(--space-8);
  font-size: var(--text-xl);
}

.card {
  margin-top: var(--space-6);
}

.card h2,
.card p {
  margin: 0;
}

.card,
.sent,
form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.card > :deep(.btn),
.sent > :deep(.btn),
form > :deep(.btn) {
  justify-self: start;
}

fieldset {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  padding: 0 0 var(--space-2);
  font-weight: 600;
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}
</style>
