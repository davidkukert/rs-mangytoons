# Testes end-to-end

Playwright + axe-core contra os serviços **já em execução** (API, leitor e painel),
com o seed de desenvolvimento aplicado.

| Arquivo | Cobre |
|---------|-------|
| `tests/reader.spec.ts` | cadastro, catálogo, biblioteca e favorito, leitura vertical e paginada (RTL, tema sépia), progresso salvo e retomado em outro dispositivo, histórico e perfil, estados de indisponível e erro |
| `tests/admin.spec.ts` | leitor barrado no painel; criação de obra, capa, capítulo, envio, reordenação e remoção de páginas, publicação, histórico, lixeira e restauração em massa; taxonomia, suspensão de conta e auditoria |
| `tests/accessibility.spec.ts` | axe (WCAG 2.1 A/AA, violações sérias ou críticas) nas páginas principais dos dois frontends, nos três temas, no visualizador e sem rolagem horizontal em telas pequenas |

```bash
cd e2e && npm ci
npx playwright install chromium          # ou use o Edge/Chrome instalado:
export E2E_BROWSER_CHANNEL=msedge        # (opcional)
export E2E_ADMIN_LOGIN=admin@example.local
export E2E_ADMIN_PASSWORD=...            # senha do admin do seed (SEED_ADMIN_PASSWORD)
npm test
```

Variáveis:

- `E2E_READER_URL` (padrão `http://localhost:3000`);
- `E2E_ADMIN_URL` (padrão `http://localhost:3001`);
- `E2E_API_URL` (padrão `http://127.0.0.1:8787/graphql`);
- `E2E_ADMIN_LOGIN` e `E2E_ADMIN_PASSWORD`. Sem senha, os testes do painel são
  ignorados.
- `E2E_IGNORE_HTTPS_ERRORS=1` aceita certificados de uma CA privada (stack local ou
  de staging com `TLS=internal`). Junto com ela, use `NODE_TLS_REJECT_UNAUTHORIZED=0`
  para as chamadas diretas à API.

Contra uma stack de produção ou staging, sem o seed de desenvolvimento, rode só
`tests/admin.spec.ts`: ele cria o próprio conteúdo. Os demais testes dependem das
obras do seed.

Os dados criados (obras com título iniciado por `Obra E2E` e tags `tag-e2e-*`) são
removidos no final (`teardown.ts`). As contas de leitor criadas pelos testes
continuam no banco local. O cadastro é limitado a 10 por hora por IP: em execuções
repetidas, reinicie a API para zerar os limites em memória.

Os testes não usam conteúdo real: todas as imagens são geradas na hora (gradientes PNG).
