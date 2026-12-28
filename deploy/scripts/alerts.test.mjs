// Runs alerts.sh against a made-up server, Docker and Telegram.
//   node --test deploy/scripts/alerts.test.mjs      (Linux, bash and curl)
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { after, beforeEach, test } from 'node:test'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const token = '123456:made-up_token'
const dir = mkdtempSync(join(tmpdir(), 'mt-alerts-'))
const deploy = join(dir, 'deploy')
const state = join(dir, 'state')
const backups = join(dir, 'backups')
let world, sent

const server = createServer((req, res) => {
  let body = ''
  req.on('data', d => body += d).on('end', () => {
    const answer = (status, text = '') => { res.statusCode = status; res.end(text) }
    if (req.url === `/bot${token}/sendMessage`) {
      if (world.telegramDown) return answer(500)
      sent.push(Object.fromEntries(new URLSearchParams(body)))
      return answer(200, '{"ok":true}')
    }
    if (req.url === `/bot${token}/getMe`) return answer(200, '{"ok":true,"result":{"id":1,"username":"mt_test_bot"}}')
    if (req.url === `/bot${token}/getUpdates`) return answer(200, JSON.stringify({ ok: true, result: world.updates() }))
    if (req.url.startsWith('/bot')) return answer(401)
    if (req.url === '/metrics') return req.headers.authorization === 'Bearer metrics-secret' && world.metrics ? answer(200, world.metrics) : answer(401)
    const status = world.sites[req.headers.host.split('.')[0]]
    // a list: one answer for each time
    answer(Array.isArray(status) ? status.shift() ?? 200 : status)
  })
})
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
const at = `127.0.0.1:${server.address().port}`
after(() => { server.close(); rmSync(dir, { recursive: true, force: true }) })

const seconds = () => Math.floor(Date.now() / 1000)
const metrics = (over = {}) => Object.entries({
  mangytoons_uptime_seconds: 5000,
  'http_requests_total{route="/graphql",status="5xx"}': 0,
  'http_request_duration_seconds_bucket{route="/graphql",le="1"}': 1000,
  'http_request_duration_seconds_count{route="/graphql"}': 1000,
  graphql_operations_total: 1000,
  graphql_operations_with_errors_total: 0,
  http_rate_limited_total: 0,
  scheduled_publication_failures_total: 0,
  scheduled_publication_last_run_timestamp_seconds: seconds(),
  'db_pool_connections{state="open"}': 5,
  'db_pool_connections{state="idle"}': 4,
  ...over,
}).map(([k, v]) => `${k} ${v}`).join('\n')

function run(command, { input = '', env = {} } = {}) {
  return new Promise((resolve) => {
    const child = spawn(join(deploy, 'scripts/alerts.sh'), [command], {
      env: {
        PATH: `${join(dir, 'bin')}:${process.env.PATH}`, ALERTS_SCHEME: 'http', ALERTS_PAUSE: '0', SETUP_WAIT: '0', SETUP_TRIES: '3',
        ALERTS_STATE: state, TELEGRAM_API: `http://${at}`, METRICS_URL: `http://${at}/metrics`, MEMINFO: join(dir, 'meminfo'), NO_PROXY: '*', ...env,
      },
    })
    let out = ''
    child.stdout.on('data', d => { out += d; world.onOutput?.(out) })
    child.stderr.on('data', d => out += d)
    child.on('close', code => {
      assert.ok(!out.includes(token), 'the token is never printed')
      resolve({ code, out })
    })
    child.stdin.end(input)
  })
}
const texts = () => sent.map(m => m.text)
const stamp = hours => new Date(Date.now() - hours * 3600_000).toISOString().replace(/[-:]|\.\d+/g, '')
const conf = extra => writeFileSync(join(deploy, 'alerts.env'), `TELEGRAM_BOT_TOKEN=${token}\nTELEGRAM_CHAT_ID=42\nBACKUP_DIR=${backups}\nDISK_LIMIT=101\nDAILY_HOUR=\n${extra ?? ''}`)

beforeEach(() => {
  for (const d of [deploy, state, backups]) rmSync(d, { recursive: true, force: true })
  for (const d of ['deploy/scripts', 'deploy/env', 'bin']) mkdirSync(join(dir, d), { recursive: true })
  mkdirSync(join(backups, stamp(3)), { recursive: true })
  cpSync(join(here, 'alerts.sh'), join(deploy, 'scripts/alerts.sh'))
  cpSync(join(here, '../env/alerts.env.example'), join(deploy, 'env/alerts.env.example'))
  writeFileSync(join(deploy, '.env'), ['ENVIRONMENT=production', 'ADMIN_ALLOWED_IPS=0.0.0.0/0 ::/0',
    ...['API', 'READER', 'ADMIN', 'MEDIA'].map(n => `${n}_DOMAIN=${n.toLowerCase()}.localhost`), `PUBLIC_PORT_SUFFIX=:${server.address().port}`].join('\n') + '\n')
  writeFileSync(join(deploy, 'api.env'), 'METRICS_TOKEN=metrics-secret\n')
  writeFileSync(join(dir, 'bin/docker'), `#!/bin/sh\ncat "${dir}/containers"\n`)
  chmodSync(join(dir, 'bin/docker'), 0o755)
  writeFileSync(join(dir, 'containers'), 'migrate|Exited (0) 2 hours ago\napi|Up 2 hours (healthy)\n')
  writeFileSync(join(dir, 'meminfo'), 'MemTotal: 1000 kB\nMemAvailable: 500 kB\n')
  world = { sites: { api: 200, reader: 200, admin: 403, media: 403 }, metrics: metrics(), updates: () => [] }
  sent = []
  conf()
})

test('says nothing while all is well', async () => {
  const { code, out } = await run('check')
  assert.equal(code, 0, out)
  assert.deepEqual(sent, [])
})

test('tells once of a problem, reminds, and tells when it is over', async () => {
  world.sites.reader = 502
  await run('check')
  assert.deepEqual(texts(), ['Mangytoons\n🔴 Site fora do ar (erro 502)'])
  assert.equal(sent[0].chat_id, '42')
  await run('check')
  assert.equal(sent.length, 1)
  const old = seconds() - 25 * 3600
  utimesSync(join(state, 'open/reader'), old, old)
  await run('check')
  assert.equal(texts()[1], 'Mangytoons\n🔴 Continua: Site fora do ar (erro 502)')
  world.sites.reader = 200
  await run('check')
  assert.equal(texts()[2], 'Mangytoons\n✅ Resolvido: Site fora do ar (erro 502)')
  await run('check')
  assert.equal(sent.length, 3)
})

test('a failure that passes in seconds is no alert', async () => {
  world.sites.api = [503, 200]
  await run('check')
  assert.deepEqual(sent, [])
})

test('tries again when Telegram did not take the message', async () => {
  world.sites.api = 503
  world.telegramDown = true
  assert.notEqual((await run('check')).code, 0)
  world.telegramDown = false
  await run('check')
  assert.deepEqual(texts(), ['Mangytoons\n🔴 API sem o banco ou sem o armazenamento de imagens'])
})

test('containers, memory, disk and backups', async () => {
  writeFileSync(join(dir, 'containers'), 'api|Up 2 hours (unhealthy)\npages|Restarting (1) 5 seconds ago\npostgres|Exited (137) 1 minute ago\n')
  writeFileSync(join(dir, 'meminfo'), 'MemTotal: 1000 kB\nMemAvailable: 50 kB\n')
  rmSync(backups, { recursive: true })
  mkdirSync(join(backups, stamp(30)), { recursive: true })
  writeFileSync(join(backups, '.offsite'), '')
  const old = seconds() - 40 * 3600
  utimesSync(join(backups, '.offsite'), old, old)
  conf('DISK_LIMIT=0\n')
  await run('check')
  assert.equal(sent.length, 1)
  for (const part of ['Serviço api está com problema', 'Serviço pages não consegue iniciar', 'Serviço postgres parou com erro',
    'Memória quase cheia: 5% livre', 'O último backup tem 30 horas', 'fora do servidor tem 40 horas', 'Disco quase cheio']) assert.match(sent[0].text, new RegExp(part))
})

test('metrics: compared with the last run, with a minimum of cases', async () => {
  await run('check')
  world.metrics = metrics({ 'http_requests_total{route="/graphql",status="5xx"}': 2, 'http_request_duration_seconds_count{route="/graphql"}': 1010,
    'http_request_duration_seconds_bucket{route="/graphql",le="1"}': 1005 })
  await run('check')
  assert.deepEqual(sent, [], 'too few to matter')
  world.metrics = metrics({ 'http_requests_total{route="/graphql",status="5xx"}': 32, 'http_request_duration_seconds_count{route="/graphql"}': 1210,
    'http_request_duration_seconds_bucket{route="/graphql",le="1"}': 1105, graphql_operations_total: 1100, graphql_operations_with_errors_total: 50,
    scheduled_publication_failures_total: 1, scheduled_publication_last_run_timestamp_seconds: seconds() - 900, 'db_pool_connections{state="idle"}': 0 })
  await run('check')
  assert.equal(sent.length, 1)
  for (const part of ['30 de 200 pedidos falharam', '100 de 200 pedidos passaram', '50 de 100', 'capítulo agendado não pôde', 'está parada', 'sem conexões livres']) assert.match(sent[0].text, new RegExp(part))
  // without metrics nobody knows if it was solved
  world.metrics = ''
  await run('check')
  assert.doesNotMatch(sent[1].text, /Resolvido/)
  assert.match(sent[1].text, /métricas da API não respondem/)
})

test('a restart is told once and is no problem to solve', async () => {
  await run('check')
  world.metrics = metrics({ mangytoons_uptime_seconds: 60 })
  await run('check')
  await run('check')
  assert.deepEqual(texts(), ['Mangytoons\nℹ️ A API reiniciou.'])
})

test('the daily summary comes once and without sound', async () => {
  conf('DAILY_HOUR=0\n')
  await run('check')
  await run('check')
  assert.equal(sent.length, 1)
  assert.equal(sent[0].disable_notification, 'true')
  assert.match(sent[0].text, /Tudo certo[^]*Memória: 50% livre\nÚltimo backup: há 3 horas/)
})

test('status prints and sends nothing', async () => {
  world.sites.reader = 502
  const { out } = await run('status')
  assert.match(out, /PROBLEMA: Site fora do ar/)
  assert.deepEqual(sent, [])
  assert.ok(!existsSync(state))
})

test('setup only takes the chat that has the code, and keeps the file private', async () => {
  rmSync(join(deploy, 'alerts.env'))
  let code
  world.onOutput = out => code ??= out.match(/start=(\w+)/)?.[1]
  const chat = (id, text) => ({ update_id: id, message: { message_id: 1, from: { id, first_name: 'X' }, chat: { id, first_name: 'X', type: 'private' }, date: 1, text } })
  world.updates = () => [chat(666, '/start'), ...code ? [chat(77, `/start ${code}`)] : [], chat(667, 'oi')]
  const { code: exit, out } = await run('setup', { input: `${token}\n` })
  assert.equal(exit, 0, out)
  const file = readFileSync(join(deploy, 'alerts.env'), 'utf8')
  assert.match(file, /^TELEGRAM_CHAT_ID=77$/m)
  assert.match(file, /^DISK_LIMIT=85$/m)
  assert.equal(statSync(join(deploy, 'alerts.env')).mode & 0o777, 0o600)
  assert.equal(sent[0].chat_id, '77')
})

test('setup refuses a wrong token', async () => {
  assert.notEqual((await run('setup', { input: '1:wrong\n' })).code, 0)
})
