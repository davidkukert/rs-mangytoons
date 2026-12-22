import type { PublicListCard, ReadingListState } from '~/graphql/types'

/** What went wrong with a list, naming the limits. */
export function listError(e: unknown): string {
  const text = e instanceof Error ? e.message : ''
  if (/at most \d+ lists/.test(text)) return 'Você já tem 50 listas, que é o limite. Exclua uma para criar outra.'
  if (/at most \d+ works/.test(text)) return 'Esta lista já tem 200 obras, que é o limite.'
  return errorMessage(e)
}

export const workCountLabel = (n: number) => (n === 1 ? '1 obra' : `${n} obras`)

export const likeCountLabel = (n: number) => (n === 1 ? '1 curtida' : `${n} curtidas`)
export const publicListMeta = (l: PublicListCard) => [`De ${l.owner}`, workCountLabel(l.workCount), l.likeCount ? likeCountLabel(l.likeCount) : ''].filter(Boolean).join(' · ')

/** Who sees a list now, for its owner. */
export const LIST_STATE_LABEL: Record<ReadingListState, string> = {
  PRIVATE: 'Só você vê',
  PUBLIC: 'Pública',
  IN_REVIEW: 'Em análise',
  REFUSED: 'Não aprovada',
  HIDDEN: 'Oculta pela moderação',
}
/** What it means, when it is not obvious. */
export const LIST_STATE_HELP: Partial<Record<ReadingListState, string>> = {
  IN_REVIEW: 'O nome ou a descrição tem uma palavra que precisa de avaliação. Enquanto a moderação não decide, só você vê a lista. A resposta chega no sino.',
  REFUSED: 'A moderação não aprovou o nome ou a descrição, e só você vê a lista. Mude o texto e publique de novo.',
  HIDDEN: 'A moderação tirou esta lista do ar. Só você continua vendo.',
}

/** The same for the public page. */
export const PROFILE_STATE_HELP: Partial<Record<ReadingListState, string>> = {
  IN_REVIEW: 'Seu nome ou o texto tem uma palavra que precisa de avaliação. Enquanto a moderação não decide, só você vê a página. A resposta chega no sino.',
  REFUSED: 'A moderação não aprovou seu nome ou o texto, e a página foi desligada. Mude o que está escrito e ligue de novo.',
  HIDDEN: 'A moderação tirou sua página do ar. Só você continua vendo.',
}

/** Why someone reports a comment, a list or a profile. */
export const REPORT_REASONS = [
  { value: 'OFFENSIVE', label: 'Ofensa ou discurso de ódio' },
  { value: 'SPOILER', label: 'Spoiler sem aviso' },
  { value: 'SPAM', label: 'Propaganda ou repetição' },
  { value: 'OTHER', label: 'Outro motivo' },
]
