# deploy/

Arquivos de produção e staging. O procedimento completo está em
[`docs/operations/deploy.md`](../docs/operations/deploy.md).

| Caminho | Conteúdo |
|---------|----------|
| `compose.yaml` | stack: proxy, migrate, api, reader, admin (+ perfis `db`, `storage`, `observability`) |
| `Caddyfile` | HTTPS, HSTS, roteamento por domínio, bloqueio de `/metrics`, restrição opcional do painel |
| `web/` | imagem dos frontends (nginx sem root, `API_URL` e CSP definidas na partida) |
| `env/` | modelos de configuração por ambiente (copie para `.env` e `api.env`, que não são versionados) |
| `scripts/` | `backup.sh`, `offsite.sh` (cópia fora do servidor), `restore.sh`, `restore-test.sh`, `smoke.mjs` e `alerts.sh` (alertas no Telegram) |
| `observability/` | coleta do Prometheus e regras de alerta |

A imagem da API é construída por `apps/api/Dockerfile`.
