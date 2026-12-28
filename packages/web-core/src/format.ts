/** pt-BR labels and formatting helpers. */

export const WORK_TYPE_LABEL: Record<string, string> = {
  MANGA: 'Mangá', MANHWA: 'Manhwa', MANHUA: 'Manhua', WEBTOON: 'Webtoon', COMIC: 'Quadrinho', OTHER: 'Outro',
}
export const WORK_STATUS_LABEL: Record<string, string> = {
  ONGOING: 'Em andamento', COMPLETED: 'Concluída', HIATUS: 'Em hiato', CANCELLED: 'Cancelada', UPCOMING: 'Em breve',
}
export const LIBRARY_STATUS_LABEL: Record<string, string> = {
  READING: 'Lendo', PLAN_TO_READ: 'Quero ler', COMPLETED: 'Concluída', ON_HOLD: 'Pausada', DROPPED: 'Abandonada',
}
export const RATING_LABEL: Record<string, string> = { SAFE: 'Livre', SUGGESTIVE: 'Sugestivo', MATURE: 'Adulto' }
export const DIRECTION_LABEL: Record<string, string> = {
  RTL: 'Direita para a esquerda', LTR: 'Esquerda para a direita', VERTICAL: 'Rolagem vertical',
}
export const SORT_LABEL: Record<string, string> = {
  UPDATED_DESC: 'Atualizadas', LATEST_CHAPTER: 'Novos capítulos', POPULAR: 'Populares', TOP_RATED: 'Mais bem avaliadas', TITLE_ASC: 'Título (A–Z)', CREATED_DESC: 'Adicionadas',
}

/** The average rating is public from this many ratings on (rule of the API). */
export const MIN_RATINGS = 5

/** Average rating with one decimal: "8,4". */
export function formatRating(average: number): string {
  return average.toLocaleString('pt-BR', { minimumFractionDigits: 1, maximumFractionDigits: 1 })
}

const rtf = new Intl.RelativeTimeFormat('pt-BR', { numeric: 'auto' })

/** "há 3 dias", "ontem", ... */
export function relativeTime(iso: string | null | undefined, now = Date.now()): string {
  if (!iso) return ''
  const diff = (Date.parse(iso) - now) / 1000
  const abs = Math.abs(diff)
  const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ['year', 31_536_000], ['month', 2_592_000], ['week', 604_800], ['day', 86_400], ['hour', 3600], ['minute', 60],
  ]
  for (const [unit, secs] of units) {
    if (abs >= secs) return rtf.format(Math.round(diff / secs), unit)
  }
  return 'agora'
}

export function chapterLabel(c: { displayNumber: string, title?: string | null }): string {
  return c.title && !/^Cap[ií]tulo \d/.test(c.title) ? `Cap. ${c.displayNumber} — ${c.title}` : `Capítulo ${c.displayNumber}`
}

export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '—'
  return new Intl.DateTimeFormat('pt-BR', { dateStyle: 'short', timeStyle: 'short' }).format(new Date(iso))
}

/** Answers of the API that people meet in normal use. */
const KNOWN: Record<string, string> = {
  'works for adults are off': 'As obras adultas estão desativadas. Quem cuida da segurança do site pode liberá-las no painel.',
  'taken down for copyright': 'Fora do ar por direitos autorais. Só volta com uma nova decisão da equipe do site.',
  'the site takes one network at a time': 'O site usa uma rede por vez. Desligue a outra antes.',
  'someone already decided this': 'Outra pessoa já decidiu este pedido. Atualize a página.',
  'it was already contested': 'Este pedido já foi contestado.',
  'this site cannot send e-mails': 'O formulário está fora do ar agora. Use o contato desta página.',
  'the confirmation e-mail could not be sent': 'Não conseguimos enviar o e-mail de confirmação. Confira o endereço e tente de novo.',
  'the panel asks for two-step sign-in': 'O painel exige a verificação em duas etapas.',
  'turn on your own two-step sign-in first': 'Ligue primeiro a sua verificação em duas etapas, em Minha conta.',
  'two-step sign-in is already on': 'A verificação em duas etapas já está ligada. Atualize a página.',
  'two-step sign-in is off': 'A verificação em duas etapas já está desligada. Atualize a página.',
  'the payment provider did not answer': 'O meio de pagamento não respondeu. Tente de novo em instantes.',
  'the time to give up is over': 'O prazo para desistir desta compra terminou.',
  'the group reached its chapters of the day': 'O grupo já criou todos os capítulos permitidos por dia. Continue amanhã ou fale com a equipe do site.',
  'the group has no space left for these files': 'O grupo não tem mais espaço para estes arquivos. Fale com a equipe do site.',
  'the group can only change drafts': 'Este capítulo já saiu das mãos do grupo. Para mudar algo, fale com a equipe do site.',
  'chapter is under review; take it back first': 'O capítulo está em revisão. Retire da revisão para mudar.',
  'chapter is not under review': 'O capítulo não está mais em revisão. Atualize a página.',
  'chapter is already published': 'O capítulo já está publicado. Atualize a página.',
  'chapter is paid': 'Leitores pagaram por este capítulo: só a equipe do site pode tirá-lo do ar.',
  'a request already waits for an answer': 'Você já tem um pedido esperando resposta.',
  'another group has this name or address': 'Já existe um grupo com este nome.',
  '10 suggestions already wait for an answer': 'O grupo já tem 10 sugestões esperando resposta.',
  'it was already answered': 'Esta sugestão já foi respondida. Atualize a página.',
  'the request took too long': 'A resposta demorou demais. Confira sua conexão e tente de novo.',
  'the images take too long to convert; send fewer at a time': 'O servidor demorou demais para converter a imagem. Tente de novo em instantes.',
  'the order was not paid': 'Esta compra não está paga.',
}

/** User-facing message for an error thrown by the API client. */
export function errorMessage(e: unknown): string {
  if (e && typeof e === 'object' && 'code' in e) {
    const code = (e as { code: string }).code
    switch (code) {
      case 'NETWORK_ERROR':
      case 'SERVICE_UNAVAILABLE':
        return 'O serviço está indisponível no momento. Tente novamente em instantes.'
      case 'TIMEOUT':
        return KNOWN[(e as unknown as Error).message] ?? (e as unknown as Error).message
      case 'RATE_LIMITED':
        return 'Muitas tentativas. Aguarde um pouco e tente novamente.'
      case 'UNAUTHENTICATED':
        return 'Sua sessão expirou. Entre novamente.'
      case 'FORBIDDEN':
        return 'Você não tem permissão para isso.'
      case 'NOT_FOUND':
        return 'Conteúdo não encontrado.'
    }
  }
  if (e instanceof Error && e.message) return KNOWN[e.message] ?? e.message
  return 'Algo deu errado. Tente novamente.'
}
