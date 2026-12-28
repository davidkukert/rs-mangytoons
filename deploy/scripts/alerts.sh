#!/usr/bin/env bash
# Watches the server and tells a Telegram chat when something is wrong, and when
# it is fine again. No container and no database: cron runs it every 5 minutes.
#
#   deploy/scripts/alerts.sh setup     asks for the bot token and finds the chat
#   deploy/scripts/alerts.sh status    prints what it sees; sends nothing
#   deploy/scripts/alerts.sh test      sends a test message
#   deploy/scripts/alerts.sh check     what cron runs
#
# Settings in deploy/alerts.env (made by `setup`, see env/alerts.env.example).
# Messages only have names of services, counts and sizes: never a log line, an
# address or anything about a reader. The token is never printed, nor passed in
# the arguments of a command, where other processes could see it.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/.."
umask 077

conf="${ALERTS_ENV:-alerts.env}"
[[ "$conf" == */* ]] || conf="./$conf"
usage="usage: alerts.sh setup | status | test | check"
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
stack() { [ ! -f .env ] || sed -n "s/^$1=//p" .env | tail -1; }   # one value of deploy/.env

if [ -f "$conf" ]; then . "$conf"; fi
telegram="${TELEGRAM_API:-https://api.telegram.org}"
state="${ALERTS_STATE:-/var/lib/mangytoons-alerts}"
backups="${BACKUP_DIR:-}"
disk_limit="${DISK_LIMIT:-85}"
backup_hours="${BACKUP_MAX_HOURS:-26}"
daily_hour="${DAILY_HOUR-9}"
again_hours="${REMIND_HOURS:-24}"
pause="${ALERTS_PAUSE:-45}"
export TZ="${ALERTS_TZ:-America/Sao_Paulo}"
now="$(date +%s)"

# ---- Telegram ---------------------------------------------------------------

# telegram_call METHOD [curl options]: the address has the token, so it goes in stdin
telegram_call() {
  local method="$1"; shift
  printf 'url = "%s/bot%s/%s"\n' "$telegram" "$TELEGRAM_BOT_TOKEN" "$method" \
    | curl -sf --max-time 20 --retry 2 -K - "$@"
}
send() { # TEXT [silent]
  telegram_call sendMessage -o /dev/null --data-urlencode "chat_id=$TELEGRAM_CHAT_ID" \
    --data-urlencode "text=$1" -d "disable_notification=${2:-false}" \
    || { echo "error: Telegram did not take the message" >&2; return 1; }
}
need_conf() {
  [ -n "${TELEGRAM_BOT_TOKEN:-}" ] && [ -n "${TELEGRAM_CHAT_ID:-}" ] || die "run alerts.sh setup first ($conf)"
}

setup() {
  local bot code line="" i
  echo "Cole o token que o @BotFather mostrou e aperte Enter (ele não aparece na tela):"
  read -rs TELEGRAM_BOT_TOKEN
  [[ "$TELEGRAM_BOT_TOKEN" =~ ^[0-9]+:[A-Za-z0-9_-]+$ ]] || die "isso não parece um token de bot"
  bot="$(telegram_call getMe | sed -n 's/.*"username":"\([^"]*\)".*/\1/p')" || true
  [ -n "$bot" ] || die "o Telegram não aceitou esse token"
  # the code proves that the chat is of who is here, not of a stranger who found the bot
  code="$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')"
  echo "Abra este endereço no celular ou no computador e toque em Iniciar:"
  echo "  https://t.me/$bot?start=$code"
  echo "Esperando (até 5 minutos)..."
  for ((i = 0; i < ${SETUP_TRIES:-100}; i++)); do
    line="$(telegram_call getUpdates | sed 's/{"update_id"/\n&/g' | grep -F "$code" | head -1)" || true
    [ -z "$line" ] || break
    sleep "${SETUP_WAIT:-3}"
  done
  TELEGRAM_CHAT_ID="$(sed -n 's/.*"chat":{"id":\(-\{0,1\}[0-9]*\).*/\1/p' <<< "$line")"
  [ -n "$TELEGRAM_CHAT_ID" ] || die "nenhuma mensagem chegou ao bot; rode setup de novo"
  # keeps the other settings
  { if [ -f "$conf" ]; then grep -vE '^TELEGRAM_(BOT_TOKEN|CHAT_ID)=' "$conf" || true
    else grep -vE '^TELEGRAM_(BOT_TOKEN|CHAT_ID)=' env/alerts.env.example; fi
    printf 'TELEGRAM_BOT_TOKEN=%s\nTELEGRAM_CHAT_ID=%s\n' "$TELEGRAM_BOT_TOKEN" "$TELEGRAM_CHAT_ID"
  } > "$conf.new"
  mv "$conf.new" "$conf"
  send "✅ Mangytoons: este chat vai receber os alertas do servidor."
  echo "Pronto: a mensagem de teste foi enviada, e a configuração está em $conf."
}

# ---- What is wrong now ------------------------------------------------------

declare -A P=()      # problem -> text
metrics=""
metric() { awk -v n="$1" '$1 == n { print $2; f = 1 } END { if (!f) print 0 }' <<< "${2-$metrics}"; }
scheme="${ALERTS_SCHEME:-https}"

# A 4xx is an answer (a panel closed by IP, Cloudflare asking for a browser)
site() { # KEY NAME DOMAIN PATH
  [ -n "$3" ] || return 0
  local status
  status="$(curl -s -o /dev/null -w '%{http_code}' --max-time 15 "$scheme://$3$(stack PUBLIC_PORT_SUFFIX)$4")" || true
  case "$status" in
    [1-4]??) ;;
    503) [ "$1" != api ] && P[$1]="$2 fora do ar (erro 503)" || P[$1]="API sem o banco ou sem o armazenamento de imagens" ;;
    000|"") P[$1]="$2 não responde" ;;
    *) P[$1]="$2 fora do ar (erro $status)" ;;
  esac
}

api_metrics() {
  local token ip url="${METRICS_URL:-}"
  metrics=""
  token="$([ ! -f api.env ] || { . ./api.env; printf %s "${METRICS_TOKEN:-}"; })"
  [ -n "$token" ] || return 0
  if [ -z "$url" ]; then
    ip="$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}' \
      "$(docker ps -q --filter "label=com.docker.compose.project=$project" --filter label=com.docker.compose.service=api \
        --filter label=com.docker.compose.oneoff=False | head -1)" 2> /dev/null | cut -d' ' -f1)" || true
    [ -z "$ip" ] || url="http://$ip:8787/metrics"
  fi
  [ -z "$url" ] || metrics="$(printf 'header = "Authorization: Bearer %s"\n' "$token" \
    | curl -sf --noproxy '*' --max-time 10 -K - "$url")" || metrics=""
  [ -n "$metrics" ] || [ -n "${P[api]:-}" ] || P[metrics]="As métricas da API não respondem"
}

newest_backup() { find "$backups" -mindepth 1 -maxdepth 1 -type d -name '[0-9]*T[0-9]*Z' -printf '%f\n' 2> /dev/null | sort | tail -1; }
stamp_age() { # hours since a name such as 20261228T065000Z
  local s="$1"
  echo $(((now - $(date -u -d "${s:0:4}-${s:4:2}-${s:6:2} ${s:9:2}:${s:11:2}:${s:13:2}" +%s)) / 3600))
}
disks() { df -P / ${backups:+"$backups"} /var/lib/docker 2> /dev/null | awk 'NR > 1 && !seen[$6]++ { sub("%", "", $5); print $5, $6 }'; }
memory_free() { awk '/^MemTotal/ { t = $2 } /^MemAvailable/ { a = $2 } END { print int(a * 100 / t) }' "${MEMINFO:-/proc/meminfo}"; }

look() {
  P=()
  site api "API" "$(stack API_DOMAIN)" /ready
  site reader "Site" "$(stack READER_DOMAIN)" /healthz
  site admin "Painel" "$(stack ADMIN_DOMAIN)" /healthz
  site media "Endereço das imagens" "$(stack MEDIA_DOMAIN)" /

  local service status list used mount free last age
  if list="$(docker ps -a --filter "label=com.docker.compose.project=$project" --filter label=com.docker.compose.oneoff=False \
    --format '{{.Label "com.docker.compose.service"}}|{{.Status}}' 2> /dev/null)"; then
    while IFS='|' read -r service status; do
      case "$status" in
        "Exited (0)"*) ;;   # a job that ended, or someone stopped it
        Exited*|Dead*) P[service-$service]="Serviço $service parou com erro" ;;
        Restarting*) P[service-$service]="Serviço $service não consegue iniciar" ;;
        *"(unhealthy)"*) P[service-$service]="Serviço $service está com problema (unhealthy)" ;;
      esac
    done <<< "$list"
  else
    P[docker]="O Docker não responde"
  fi

  while read -r used mount; do
    [ "$used" -lt "$disk_limit" ] || P[disk-${mount//\//_}]="Disco quase cheio: $used% usado em $mount"
  done < <(disks)
  free="$(memory_free)"
  [ "$free" -ge 7 ] || P[memory]="Memória quase cheia: $free% livre"

  if [ -n "$backups" ]; then
    last="$(newest_backup)"
    if [ -z "$last" ]; then P[backup]="Nenhum backup encontrado"
    else
      age="$(stamp_age "$last")"
      [ "$age" -lt "$backup_hours" ] || P[backup]="O último backup tem $age horas"
    fi
    # left by offsite.sh push
    if [ -f "$backups/.offsite" ]; then
      age=$(((now - $(stat -c %Y "$backups/.offsite")) / 3600))
      [ "$age" -lt "$backup_hours" ] || P[offsite]="A última cópia do backup fora do servidor tem $age horas"
    fi
  fi

  api_metrics
  [ -n "$metrics" ] || return 0
  local run up; run="$(metric scheduled_publication_last_run_timestamp_seconds)"; up="$(metric mangytoons_uptime_seconds)"
  if [ "$up" -gt 300 ] && [ $((now - run)) -gt 300 ]; then
    P[m-stalled]="A publicação de capítulos agendados está parada há mais de 5 minutos"
  fi
  if [ "$(metric 'db_pool_connections{state="idle"}')" = 0 ] && [ "$(metric 'db_pool_connections{state="open"}')" != 0 ]; then
    P[m-pool]="A API está sem conexões livres com o banco"
  fi
}

# What changed since the last run. A share alone would be noise on a quiet site
# (1 error in 5 requests), so it also takes a minimum of cases.
events=""
changes() {
  [ -n "$metrics" ] && [ -s "$state/metrics" ] || return 0
  local old seconds restarted=0; old="$(cat "$state/metrics")"
  seconds=$((now - $(stat -c %Y "$state/metrics"))); [ "$seconds" -gt 0 ] || seconds=1
  [ "$(metric mangytoons_uptime_seconds)" -ge "$(metric mangytoons_uptime_seconds "$old")" ] || restarted=1
  delta() { if [ $restarted = 1 ]; then metric "$1"; else echo $(($(metric "$1") - $(metric "$1" "$old"))); fi; }
  over() { [ "$1" -ge "$3" ] && [ $(($1 * 100)) -gt $(($2 * $4)) ]; }   # CASES TOTAL MINIMUM PERCENT

  local total failed slow ops errors limited unpublished
  total="$(delta 'http_request_duration_seconds_count{route="/graphql"}')"
  failed="$(delta 'http_requests_total{route="/graphql",status="5xx"}')"
  slow=$((total - $(delta 'http_request_duration_seconds_bucket{route="/graphql",le="1"}')))
  ops="$(delta graphql_operations_total)"; errors="$(delta graphql_operations_with_errors_total)"
  limited="$(delta http_rate_limited_total)"; unpublished="$(delta scheduled_publication_failures_total)"
  ! over "$failed" "$total" 5 2 || P[m-5xx]="Erros na API: $failed de $total pedidos falharam"
  ! over "$slow" "$total" 20 5 || P[m-slow]="API lenta: $slow de $total pedidos passaram de 1 segundo"
  ! over "$errors" "$ops" 20 10 || P[m-graphql]="Muitas respostas com erro na API: $errors de $ops"
  [ $((limited / seconds)) -lt 5 ] || P[m-limited]="Muitos pedidos bloqueados pelo limite: $limited em $((seconds / 60)) minutos (abuso ou limite baixo)"
  [ "$unpublished" -le 0 ] || events+="⚠️ Um capítulo agendado não pôde ser publicado. Veja no painel."$'\n'
  [ $restarted = 0 ] || events+="ℹ️ A API reiniciou."$'\n'
}

find_problems() {
  project="mangytoons-$(stack ENVIRONMENT)"; [ "$project" != mangytoons- ] || project=mangytoons-production
  look
  # only what is still wrong a little later: a deploy or a slow answer is no alert
  if [ ${#P[@]} -gt 0 ]; then
    local -A first=(); local k
    for k in "${!P[@]}"; do first[$k]=1; done
    sleep "$pause"; now="$(date +%s)"
    look
    for k in "${!P[@]}"; do [ -n "${first[$k]:-}" ] || unset "P[$k]"; done
  fi
  changes
}

summary() {
  local used mount last
  while read -r used mount; do echo "Disco $mount: $used% usado"; done < <(disks)
  echo "Memória: $(memory_free)% livre"
  [ -n "$backups" ] || return 0
  last="$(newest_backup)"
  [ -z "$last" ] || echo "Último backup: há $(stamp_age "$last") horas"
  [ ! -f "$backups/.offsite" ] || echo "Cópia fora do servidor: há $(((now - $(stat -c %Y "$backups/.offsite")) / 3600)) horas"
}

# ---- Commands ---------------------------------------------------------------

check() {
  need_conf
  mkdir -p "$state/open"
  exec 9> "$state/lock"; flock -n 9 || exit 0   # the previous run is still going
  find_problems

  local text="$events" k file sent=() gone=()
  for k in $(printf '%s\n' "${!P[@]}" | sort); do
    file="$state/open/$k"
    if [ ! -f "$file" ]; then text+="🔴 ${P[$k]}"$'\n'
    elif [ $((now - $(stat -c %Y "$file"))) -ge $((again_hours * 3600)) ]; then text+="🔴 Continua: ${P[$k]}"$'\n'
    else continue; fi
    sent+=("$k")
  done
  for file in "$state"/open/*; do
    [ -f "$file" ] || continue
    k="${file##*/}"
    [ -z "${P[$k]:-}" ] || continue
    [[ "$k" != m-* ]] || [ -n "$metrics" ] || continue   # unknown, not solved
    text+="✅ Resolvido: $(cat "$file")"$'\n'; gone+=("$file")
  done
  # state changes only after the message went out: otherwise the next run tries again
  if [ -n "$text" ]; then send "Mangytoons"$'\n'"${text%$'\n'}"; fi
  for k in "${sent[@]}"; do printf '%s' "${P[$k]}" > "$state/open/$k"; done
  [ ${#gone[@]} = 0 ] || rm -f -- "${gone[@]}"
  [ -z "$metrics" ] || printf '%s\n' "$metrics" > "$state/metrics"

  # a day without this message means that the server itself is gone
  if [ -n "$daily_hour" ] && [ "$((10#$(date +%H)))" -ge "$daily_hour" ] && [ "$(cat "$state/daily" 2> /dev/null)" != "$(date +%F)" ]; then
    if [ ${#P[@]} = 0 ]; then k="✅ Tudo certo no servidor hoje"; else k="🔴 Problemas em aberto: ${#P[@]}"; fi
    send "Mangytoons"$'\n'"$k"$'\n'"$(summary)" true
    date +%F > "$state/daily"
  fi
}

status() {
  local k
  find_problems
  summary
  if [ -n "$metrics" ]; then echo "Métricas da API: lidas"; else echo "Métricas da API: não lidas (METRICS_TOKEN em api.env)"; fi
  [ ${#P[@]} -gt 0 ] || echo "Nenhum problema"
  for k in "${!P[@]}"; do echo "PROBLEMA: ${P[$k]}"; done
}

case "${1:-}" in
  setup) setup ;;
  status) status ;;
  test) need_conf; send "✅ Mangytoons: teste dos alertas do servidor." && echo "enviada" ;;
  check) check ;;
  *) die "$usage" ;;
esac
