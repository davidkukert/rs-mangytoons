# Desempenho

## Como medir

```bash
# API em modo release, banco com o seed de desenvolvimento, limite global desligado
cargo build --release -p api
RATE_LIMIT_PER_MINUTE=0 RUST_LOG=warn ./target/release/api serve

node scripts/load-test.mjs --scenario catalog --concurrency 32 --duration 30
node scripts/load-test.mjs --scenario reading --concurrency 32 --duration 30 \
  --login <leitor> --password <senha>
node scripts/load-test.mjs --scenario mixed --concurrency 64 --duration 30
```

Os cenários reproduzem as consultas do leitor:

- `catalog`: home, gêneros, catálogo, busca, obra e lista de capítulos.
- `reading`: obra, capítulo com URLs assinadas e escrita de progresso para usuários
  autenticados.
- `mixed`: metade de cada.

O script termina com código 1 se mais de 1 % das requisições falhar. As métricas do
servidor (`GET /metrics`) mostram a mesma coisa do lado da API (histograma por rota,
operações GraphQL, conexões do pool).

Com `RATE_LIMIT_PER_MINUTE` ligado, o que se mede é o limite por IP: todo o tráfego
de carga sai de um único endereço. O cadastro também tem limite por IP (10 por hora),
então para cenários autenticados prefira `--login` com uma conta existente.

## Resultados de referência (fase 11)

Medições numa única máquina Windows (12 threads), com API, gerador de carga e
PostgreSQL (Docker Desktop) na mesma máquina e o seed de desenvolvimento (5 obras,
~15 capítulos, 78 páginas). Todas as execuções terminaram **sem erros**. Os números
servem para comparar mudanças, não como capacidade de produção.

| Cenário | Usuários | Pool | Vazão | p50 / p95 (principal) |
|---------|---------:|-----:|------:|-----------------------|
| catalog | 1 | 10 | 82 req/s | catálogo 14,6 / 16,4 ms; obra 18,2 / 28,9 ms |
| catalog | 32 | 10 | 488 req/s | catálogo 64 / 89 ms; obra 96 / 124 ms |
| reading (autenticado) | 1 | 10 | 62 req/s | capítulo 11,8 / 27,2 ms; progresso 13,2 / 27,2 ms |
| reading (autenticado) | 32 | 10 | 278 req/s | capítulo 93 / 144 ms; progresso 139 / 184 ms |
| mixed | 64 | 10 | 392 req/s | capítulo 194 / 260 ms; progresso 298 / 341 ms |
| mixed | 64 | 30 | 467 req/s | capítulo 145 / 203 ms; progresso 161 / 240 ms |

Observações:

- **Latência por requisição.** Com um usuário, cada consulta SQL custa 3–7 ms, quase
  tudo ida e volta até o PostgreSQL no Docker Desktop (a execução no banco fica abaixo
  de 1 ms). Por isso as otimizações cortam idas e voltas *sequenciais*:
  - os campos de uma resposta são resolvidos em paralelo com DataLoaders (capas,
    termos, criadores, contagens, último capítulo, estado do leitor e,
    nesta fase, `Chapter.work`);
  - página e `totalCount` das listagens paginadas são consultados ao mesmo tempo;
  - no leitor, a verificação de visibilidade e a carga das páginas também são
    simultâneas.
- **Sob carga**, o pool (`DATABASE_MAX_CONNECTIONS`, padrão 10) é o primeiro gargalo:
  com 30 conexões a vazão do cenário misto subiu cerca de 19 % e a latência dos
  capítulos caiu cerca de 25 %. Com 30 conexões, o gargalo passa a ser a CPU
  compartilhada: até a consulta de gêneros, servida do cache sem tocar o banco, ficou
  mais lenta. Em produção, ajuste o pool ao número de instâncias e ao
  `max_connections` do PostgreSQL.
- **Escrita de progresso** é a operação mais cara: bloqueio da linha
  (`SELECT … FOR UPDATE`), *upsert* condicional e histórico na mesma transação. O
  leitor já agrupa as escritas (debounce de ~1,5 s e envio ao sair da página).

## Peso das páginas

Medido em 24 páginas reais (WebP, 836 × 1200 px), dezembro de 2026:

| Arquivo | Peso médio | Diferença |
|---------|-----------:|----------:|
| original | 173 KB | — |
| cópia WebP de 720 px, qualidade 75 | 102 KB | −41% |
| JPEG de 720 px, qualidade 82 | 182 KB | +5% |

Por isso as páginas usam WebP. Um capítulo de 20 páginas cai de 3,4 MB para 2,0 MB com
"Economizar dados". Sem ela, páginas estreitas como essas continuam no original em celulares
de tela densa; o ganho vem nas mais largas que 1080 px. Aqui as cópias ocupam 59% a mais no
armazenamento; uma cópia de 540 px foi descartada, porque quase nenhuma tela a usaria.

## Conversão das imagens enviadas

Medida em dezembro de 2026 num processador de servidor de 2,1 GHz, em modo release, com páginas
**geradas** (degradês, traços e ruído), porque o repositório não tem páginas reais. As imagens são
convertidas uma de cada vez, com qualidade 90. O "esforço" é o `method` da libwebp: 4 é o padrão dela e
2 é o que a API usa (`CONVERT_EFFORT`).

| Página | Esforço 4 | Esforço 2 | Peso, de 4 para 2 | PSNR, de 4 para 2 |
|--------|----------:|----------:|------------------:|------------------:|
| 800 × 10 000, colorida | 1,09 s | 0,56 s | −1% | 32,2 → 32,1 dB |
| 1600 × 16 000, colorida | 10,8 s | 2,3 s | +1% | 32,5 → 32,5 dB |
| 800 × 12 000, preto e branco | 1,47 s | 0,75 s | +7% | 47,9 → 47,1 dB |

Os tempos são só da compressão; abrir um JPEG desses leva de 0,1 a 0,2 s. A VPS pode ser mais lenta: conte com
isso ao mudar o tamanho dos lotes do painel ou `UPLOAD_CONVERT_SECS`.

Envios inteiros pela API, na mesma máquina, antes e depois da mudança:

| Envio | Antes | Depois |
|-------|-------|--------|
| 4 páginas (1,6 MB) numa conexão lenta, 45 s de envio | cortado aos 30 s (408), nada guardado | guardado, resposta em 45 s |
| 10 páginas de 1600 × 16 000 (24 MB), envio imediato | resposta em 26,5 s | resposta em 16,2 s |

## Cache

| O quê | Onde | Invalidação |
|-------|------|-------------|
| Gêneros, categorias e tags ativos | memória do processo (`application::cache`, TTL 5 min) | imediata no processo que escreve; demais instâncias em até 5 min |
| URLs assinadas de mídia | determinísticas por janela de TTL/2 | expiram sozinhas (válidas por 1,5×TTL) |
| Respostas da API | **não** são armazenadas (`Cache-Control: no-store`) | — |

As respostas GraphQL incluem dados do usuário e URLs assinadas, por isso não passam
por cache HTTP. Imagens são servidas pelo storage com as URLs assinadas estáveis, o
que permite cache no navegador e em CDN.

## Índices

A migração `20261221000005_performance` adiciona índices encontrados na revisão das
consultas reais:

- `favorites(work_id)`: contagem de favoritos e obras mais lidas;
- `reading_history(last_read_at)`: atividade do painel;
- `media(deleted_at)` parcial e `works(cover_media_id)`: coleta de mídia e
  `ON DELETE SET NULL`;
- `work_id` em `library_entries`, `reading_progress` e `reading_history`, e
  `reading_history(chapter_id)`: cascatas ao excluir obras definitivamente.

A atividade diária do painel passou a usar predicados de intervalo (`>= início`)
agrupados por dia, em vez de converter a data de cada linha, para poder usar esses
índices.
