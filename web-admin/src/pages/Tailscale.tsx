import { useEffect, useMemo, useState } from 'react'
import {
  AlertTriangle,
  CheckCircle2,
  Clock,
  Copy,
  Download,
  ExternalLink,
  Globe,
  KeyRound,
  Link2,
  LogOut,
  Power,
  RefreshCw,
  Save,
  ShieldAlert,
  ShieldCheck,
  XCircle,
} from 'lucide-react'
import { api } from '../lib/api'
import { usePolledData } from '../lib/hooks'
import { fmtTime } from '../lib/format'
import { useI18n } from '../i18n'
import {
  Badge,
  Button,
  Card,
  ConfirmModal,
  ErrorBox,
  Field,
  Input,
  KV,
  PageHeader,
  Spinner,
  Stat,
  Toggle,
  toast,
} from '../components/ui'

type Tone = 'slate' | 'green' | 'red' | 'yellow' | 'brand' | 'blue' | 'purple'

type LastUpdate = {
  version: string
  ok: boolean
  error?: string
  finished_at: number
}

type TailscaleStatus = {
  installed: boolean
  enabled: boolean
  enrolled: boolean
  daemon_running: boolean
  state: string
  backend_state: string | null
  health: string[]
  tailscale_ips: string[] | null
  dns_name: string | null
  relay: string | null
  direct: boolean
  key_expiry: string | null
  expired: boolean
  client_version: string | null
  login_url: string | null
  wakelock_held: boolean
  updating: boolean
  last_update: LastUpdate | null
  hostname: string
  advertise_routes: string[]
  tailscale_ssh: boolean
  hold_wakelock: boolean
  pinned_version: string
  error?: string
}

type ReleaseInfo = {
  version: string
  sha256: string
  arch: string
  tarball?: string
}

const STATE_TONES: Record<string, Tone> = {
  healthy: 'green',
  degraded: 'red',
  connecting: 'yellow',
  starting: 'yellow',
  respawning: 'yellow',
  paused: 'slate',
  disabled: 'slate',
  awaiting_setup: 'yellow',
  needs_login: 'yellow',
  pending_approval: 'yellow',
  updating: 'yellow',
  not_installed: 'slate',
  unknown: 'slate',
}

function stateMeta(state: string, t: (key: string) => string): { label: string; tone: Tone; hint?: string } {
  const tone = STATE_TONES[state] ?? 'slate'
  const known = state in STATE_TONES
  const label = known
    ? t(state === 'unknown' ? 'common.unknown' : `ts.state.${state}`)
    : state || t('common.unknown')
  const hint = state === 'degraded' ? t('ts.state.degradedHint') : undefined
  return { label, tone, hint }
}

function displayDnsName(name: string | null) {
  if (!name) return '--'
  return name.endsWith('.') ? name.slice(0, -1) : name
}

function pathText(status: TailscaleStatus) {
  if (status.direct) return 'Direct'
  if (status.relay) return `Relay · ${status.relay}`
  return 'Relay'
}

function parseDate(value: string | null): Date | null {
  if (!value) return null
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? null : date
}

function daysUntil(date: Date | null): number | null {
  if (!date) return null
  const seconds = (date.getTime() - Date.now()) / 1000
  if (seconds < 1) return 0
  return Math.ceil(seconds / 86400)
}

function validVersion(value: string) {
  const v = value.trim()
  return v.length > 0 && /^[0-9.]+$/.test(v)
}

function validSha(value: string) {
  return /^[0-9a-fA-F]{64}$/.test(value.trim())
}

function validHostname(value: string) {
  return /^[A-Za-z0-9-]{1,63}$/.test(value.trim())
}

function validCidr(value: string) {
  const [addr, prefix, extra] = value.trim().split('/')
  if (!addr || !prefix || extra !== undefined) return false
  if (!/^\d{1,3}(\.\d{1,3}){3}$/.test(addr)) return false
  const octets = addr.split('.').map(Number)
  if (octets.some((n) => !Number.isInteger(n) || n < 0 || n > 255)) return false
  const p = Number(prefix)
  return Number.isInteger(p) && p >= 0 && p <= 32
}

function parseRoutes(value: string) {
  return value
    .split(',')
    .map((v) => v.trim())
    .filter(Boolean)
}

export default function TailscalePage() {
  const { t } = useI18n()
  const statusPoll = usePolledData<TailscaleStatus>(
    () => api.get('/api/tailscale/status'),
    5000,
  )
  const status = statusPoll.data
  const meta = stateMeta(status?.state ?? 'unknown', t)

  const [busy, setBusy] = useState('')
  const [authKey, setAuthKey] = useState('')
  const [loginUrl, setLoginUrl] = useState<string | null>(null)
  const [loginPending, setLoginPending] = useState(false)
  const [logoutWarning, setLogoutWarning] = useState<string | null>(null)

  const [hostname, setHostname] = useState('')
  const [routes, setRoutes] = useState('')
  const [holdWake, setHoldWake] = useState(true)
  const [ssh, setSsh] = useState(false)

  const [release, setRelease] = useState<ReleaseInfo | null>(null)
  const [releaseBusy, setReleaseBusy] = useState(false)
  const [updateVersion, setUpdateVersion] = useState('')
  const [updateSha, setUpdateSha] = useState('')
  const [updateSeeded, setUpdateSeeded] = useState(false)
  const [confirmUpdate, setConfirmUpdate] = useState(false)
  const [confirmDisable, setConfirmDisable] = useState(false)
  const [confirmLogout, setConfirmLogout] = useState(false)

  const routesKey = (status?.advertise_routes ?? []).join(',')

  useEffect(() => {
    if (!status) return
    setHostname(status.hostname ?? '')
    setRoutes((status.advertise_routes ?? []).join(', '))
    setHoldWake(!!status.hold_wakelock)
    setSsh(!!status.tailscale_ssh)
  }, [status?.hostname, routesKey, status?.hold_wakelock, status?.tailscale_ssh])

  useEffect(() => {
    if (status?.login_url && status.login_url !== loginUrl) {
      setLoginUrl(status.login_url)
      setLoginPending(false)
    }
  }, [status?.login_url, loginUrl])

  useEffect(() => {
    if (!updateSeeded && !updateVersion && status?.client_version) {
      setUpdateVersion(status.client_version)
      setUpdateSeeded(true)
    }
  }, [status?.client_version, updateSeeded])

  const refresh = () => statusPoll.refresh()

  const run = async (name: string, fn: () => Promise<unknown>, success: string) => {
    setBusy(name)
    try {
      await fn()
      toast.success(success)
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy('')
    }
  }

  const enable = () => run('enable', () => api.post('/api/tailscale/enable'), t('ts.enableToast'))
  const disable = () =>
    run('disable', async () => {
      await api.post('/api/tailscale/disable')
      setConfirmDisable(false)
    }, t('ts.disableToast'))

  const setup = async () => {
    const key = authKey.trim()
    if (!key) {
      toast.error(t('ts.needAuthKey'))
      return
    }
    setBusy('setup')
    try {
      await api.post('/api/tailscale/setup', { auth_key: key })
      setAuthKey('')
      setLoginUrl(null)
      toast.success(t('ts.loginOk'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy('')
    }
  }

  const requestLoginUrl = async () => {
    setBusy('login')
    try {
      const data = await api.post<any>('/api/tailscale/login-url')
      if (data?.login_url) {
        setLoginUrl(data.login_url)
        setLoginPending(false)
        toast.success(t('ts.loginLinkReady'))
      } else {
        setLoginPending(true)
        toast.info(t('ts.loginLinkWait'))
      }
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy('')
    }
  }

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text)
      toast.success(t('common.copied'))
    } catch {
      toast.error(t('common.copyFail'))
    }
  }

  const saveConfig = async () => {
    if (!validHostname(hostname)) {
      toast.error(t('ts.badHost'))
      return
    }
    const routeList = parseRoutes(routes)
    if (routeList.some((r) => !validCidr(r))) {
      toast.error(t('ts.badCidr'))
      return
    }
    setBusy('config')
    try {
      await api.put('/api/tailscale/config', {
        hostname: hostname.trim(),
        advertise_routes: routeList,
        hold_wakelock: holdWake,
        tailscale_ssh: ssh,
      })
      toast.success(t('ts.cfgSaved'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy('')
    }
  }

  const checkRelease = async () => {
    setReleaseBusy(true)
    try {
      const data = await api.get<ReleaseInfo>('/api/tailscale/release')
      setRelease(data)
      setUpdateVersion(data.version)
      setUpdateSha(data.sha256)
      toast.success(t('ts.latestToast', { ver: data.version }))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setReleaseBusy(false)
    }
  }

  const confirmInstallUpdate = () => {
    if (!validVersion(updateVersion)) {
      toast.error(t('ts.badVer'))
      return
    }
    if (!validSha(updateSha)) {
      toast.error(t('ts.badSha'))
      return
    }
    setConfirmUpdate(true)
  }

  const installUpdate = async () => {
    setBusy('update')
    try {
      await api.post('/api/tailscale/update', {
        version: updateVersion.trim(),
        sha256: updateSha.trim(),
      })
      setConfirmUpdate(false)
      toast.success(t('ts.updateStarted'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy('')
    }
  }

  const logout = async () => {
    setBusy('logout')
    try {
      const data = await api.post<any>('/api/tailscale/logout')
      setConfirmLogout(false)
      setLogoutWarning(data?.warning ?? null)
      setLoginUrl(null)
      toast.success(t('ts.logoutOk'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy('')
    }
  }

  const ips = status?.tailscale_ips ?? []
  const keyExpiryDate = parseDate(status?.key_expiry ?? null)
  const keyDays = daysUntil(keyExpiryDate)
  const health = status?.health ?? []
  const wakelockFailing = !!status?.enabled && !!status?.hold_wakelock && !status?.wakelock_held
  const versionMismatch =
    !!status?.pinned_version &&
    !!status?.client_version &&
    status.pinned_version !== status.client_version
  const installed = !!status?.installed
  const enrolled = !!status?.enrolled
  const enabled = !!status?.enabled
  const updating = !!status?.updating
  const needsLogin = !enrolled || status?.state === 'needs_login' || !!status?.expired

  const routeSummary = useMemo(() => {
    if (!status) return '--'
    return (status.advertise_routes ?? []).length ? status.advertise_routes.join(', ') : t('ts.notAdvertised')
  }, [status, t])

  if (statusPoll.loading && !status) return <Spinner text={t('ts.loading')} />
  if (statusPoll.error && !status) {
    return <ErrorBox error={statusPoll.error} onRetry={statusPoll.refresh} />
  }

  return (
    <div className="space-y-4">
      <PageHeader
        title="Tailscale"
        desc={t('ts.desc')}
        extra={
          <Button
            variant="secondary"
            size="sm"
            icon={<RefreshCw size={14} />}
            loading={statusPoll.loading}
            onClick={() => void refresh()}
          >
            {t('common.refresh')}
          </Button>
        }
      />

      {enabled && (
        <div className="flex items-start gap-2 rounded-2xl border border-amber-300/60 bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:border-amber-500/30 dark:bg-amber-500/10 dark:text-amber-200">
          <ShieldAlert size={17} className="mt-0.5 shrink-0" />
          <span>{t('ts.remoteWarn')}</span>
        </div>
      )}

      {logoutWarning && (
        <div className="flex items-start gap-2 rounded-2xl border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700 dark:border-red-500/30 dark:bg-red-500/10 dark:text-red-300">
          <AlertTriangle size={17} className="mt-0.5 shrink-0" />
          <div>
            <div className="font-medium">{t('ts.logoutWarnTitle')}</div>
            <div className="mt-1 break-all font-mono text-xs">{logoutWarning}</div>
            <div className="mt-1 text-xs opacity-80">
              <a
                href="https://login.tailscale.com/admin/machines"
                target="_blank"
                rel="noreferrer"
                className="mr-1 underline"
              >
                {t('ts.adminConsole')}
              </a>
              {t('ts.logoutWarnEnd')}
            </div>
            <Button size="sm" variant="ghost" className="mt-2" onClick={() => setLogoutWarning(null)}>
              {t('ts.ack')}
            </Button>
          </div>
        </div>
      )}

      {!!status?.error && (
        <div className="flex items-start gap-2 rounded-2xl border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700 dark:border-red-500/30 dark:bg-red-500/10 dark:text-red-300">
          <XCircle size={17} className="mt-0.5 shrink-0" />
          <span className="break-all">{status.error}</span>
        </div>
      )}

      {health.length > 0 && (
        <div className="rounded-2xl border border-amber-300/60 bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:border-amber-500/30 dark:bg-amber-500/10 dark:text-amber-200">
          <div className="flex items-center gap-2 font-medium">
            <AlertTriangle size={16} /> {t('ts.healthWarn')}
          </div>
          <ul className="mt-1 list-disc space-y-0.5 pl-5 text-xs">
            {health.map((h, i) => (
              <li key={`${i}-${h}`} className="break-all">{h}</li>
            ))}
          </ul>
        </div>
      )}

      {wakelockFailing && (
        <div className="flex items-start gap-2 rounded-2xl border border-amber-300/60 bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:border-amber-500/30 dark:bg-amber-500/10 dark:text-amber-200">
          <Clock size={17} className="mt-0.5 shrink-0" />
          <span>{t('ts.wakeFail')}</span>
        </div>
      )}

      {status?.expired && (
        <div className="flex items-start gap-2 rounded-2xl border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700 dark:border-red-500/30 dark:bg-red-500/10 dark:text-red-300">
          <AlertTriangle size={17} className="mt-0.5 shrink-0" />
          <div>
            <div className="font-medium">{t('ts.keyExpiredTitle')}</div>
            <div className="mt-1 text-xs opacity-80">
              {t('ts.keyExpiredDesc')}
            </div>
          </div>
        </div>
      )}

      {!status?.expired && keyDays != null && keyDays <= 14 && (
        <div className="flex items-start gap-2 rounded-2xl border border-amber-300/60 bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:border-amber-500/30 dark:bg-amber-500/10 dark:text-amber-200">
          <Clock size={17} className="mt-0.5 shrink-0" />
          <div>
            <div className="font-medium">{t('ts.keySoonTitle', { days: keyDays })}</div>
            <div className="mt-1 text-xs opacity-80">
              {t('ts.keySoonDesc')}
              <a
                href="https://login.tailscale.com/admin/machines"
                target="_blank"
                rel="noreferrer"
                className="mx-1 underline"
              >
                {t('ts.adminConsole')}
              </a>
            </div>
          </div>
        </div>
      )}

      {versionMismatch && (
        <div className="flex items-start gap-2 rounded-2xl border border-amber-300/60 bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:border-amber-500/30 dark:bg-amber-500/10 dark:text-amber-200">
          <AlertTriangle size={17} className="mt-0.5 shrink-0" />
          <span>
            {t('ts.verMismatch', { pinned: status?.pinned_version ?? '', running: status?.client_version ?? '' })}
          </span>
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        <Card title={t('ts.connCard')} icon={<Globe size={17} />}>
          <div className="grid grid-cols-2 gap-4">
            <Stat
              label="Tailscale"
              value={meta.label}
              sub={meta.hint ?? status?.backend_state ?? '—'}
              tone={meta.tone === 'green' ? 'green' : meta.tone === 'red' ? 'red' : meta.tone === 'yellow' ? 'yellow' : 'default'}
              icon={meta.tone === 'green' ? <ShieldCheck size={18} /> : <Globe size={18} />}
            />
            <Stat
              label={t('ts.clientVer')}
              value={status?.client_version ?? '--'}
              sub={status?.pinned_version ? t('ts.pinnedSub', { ver: status.pinned_version }) : t('ts.unpinnedSub')}
              icon={<Download size={18} />}
            />
          </div>
          <dl className="mt-3 divide-y divide-slate-100 dark:divide-white/5">
            <KV k="Tailscale IP" v={ips.length ? ips.join(', ') : '--'} mono />
            <KV k={t('ts.dnsName')} v={displayDnsName(status?.dns_name ?? null)} mono />
            <KV k={t('ts.path')} v={status ? pathText(status) : '--'} />
            <KV
              k={t('ts.keyExpiry')}
              v={
                status?.expired ? (
                  <Badge tone="red">{t('ts.expired')}</Badge>
                ) : !status?.key_expiry ? (
                  <Badge tone="green">{t('ts.neverExpire')}</Badge>
                ) : keyDays != null && keyDays <= 14 ? (
                  <Badge tone="yellow">{t('ts.inDays', { n: keyDays })}</Badge>
                ) : (
                  keyExpiryDate?.toLocaleString() ?? status?.key_expiry ?? '--'
                )
              }
            />
            <KV k={t('ts.daemon')} v={status?.daemon_running ? t('common.running') : t('common.stopped')} />
            <KV k={t('ts.stateMachine')} v={status?.state ?? '--'} mono />
          </dl>
          <div className="mt-4 flex flex-wrap gap-2">
            {!enabled ? (
              <Button
                icon={<Power size={14} />}
                loading={busy === 'enable'}
                disabled={!installed || updating}
                onClick={enable}
              >
                {t('ts.enableRemote')}
              </Button>
            ) : (
              <Button
                variant="secondary"
                icon={<Power size={14} />}
                loading={busy === 'disable'}
                disabled={updating}
                onClick={() => setConfirmDisable(true)}
              >
                {t('ts.disableRemote')}
              </Button>
            )}
            {enrolled && (
              <Button
                variant="danger"
                icon={<LogOut size={14} />}
                loading={busy === 'logout'}
                disabled={updating}
                onClick={() => setConfirmLogout(true)}
              >
                {t('ts.signOut')}
              </Button>
            )}
          </div>
        </Card>

        <Card title={t('ts.loginCard')} icon={<KeyRound size={17} />}>
          {enrolled && !needsLogin ? (
            <div className="flex items-start gap-2 text-sm text-emerald-600 dark:text-emerald-400">
              <CheckCircle2 size={17} className="mt-0.5 shrink-0" />
              <div>
                <div className="font-medium">{t('ts.signedIn')}</div>
                <div className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                  {t('ts.nodeInfo', { name: displayDnsName(status?.dns_name ?? null) })}
                  {ips.length ? ` · ${ips.join(', ')}` : ''}
                </div>
              </div>
            </div>
          ) : !installed ? (
            <div className="text-sm text-slate-500 dark:text-slate-400">
              {t('ts.installFirst')}
            </div>
          ) : (
            <div className="space-y-4">
              <div className="rounded-xl bg-slate-50 px-3 py-2 text-xs text-slate-500 dark:bg-white/5 dark:text-slate-400">
                {t('ts.pwdWarn')}
              </div>
              {enrolled && (
                <div className="rounded-xl bg-amber-50 px-3 py-2 text-xs text-amber-700 dark:bg-amber-500/10 dark:text-amber-300">
                  {t('ts.reauthWarn')}
                </div>
              )}
              <Field
                label="Auth key"
                hint={t('ts.authKeyHint')}
              >
                <div className="flex gap-2">
                  <Input
                    type="password"
                    value={authKey}
                    onChange={(e) => setAuthKey(e.target.value)}
                    placeholder="tskey-auth-..."
                    autoComplete="off"
                  />
                  <Button
                    size="sm"
                    icon={<ShieldCheck size={14} />}
                    loading={busy === 'setup'}
                    disabled={!authKey.trim() || updating}
                    onClick={setup}
                  >
                    {t('ts.signInBtn')}
                  </Button>
                </div>
              </Field>
              <div className="border-t border-slate-100 pt-3 dark:border-white/5">
                <div className="mb-2 flex items-center gap-2 text-sm font-medium text-slate-600 dark:text-slate-300">
                  <Link2 size={15} /> {t('ts.orBrowser')}
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<ExternalLink size={14} />}
                  loading={busy === 'login'}
                  disabled={updating}
                  onClick={requestLoginUrl}
                >
                  {t('ts.genLink')}
                </Button>
                {loginPending && (
                  <div className="mt-2 flex items-center gap-2 text-xs text-slate-400">
                    <Spinner text={t('ts.waitLink')} />
                  </div>
                )}
                {loginUrl && (
                  <div className="mt-2 space-y-2">
                    <a
                      href={loginUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="block break-all rounded-lg bg-slate-100 px-3 py-2 text-xs text-brand-600 hover:underline dark:bg-white/5 dark:text-brand-300"
                    >
                      {loginUrl}
                    </a>
                    <div className="flex gap-2">
                      <Button size="sm" variant="ghost" icon={<Copy size={13} />} onClick={() => void copy(loginUrl)}>
                        {t('ts.copyLink')}
                      </Button>
                      <Button
                        size="sm"
                        variant="ghost"
                        icon={<ExternalLink size={13} />}
                        onClick={() => window.open(loginUrl, '_blank', 'noopener,noreferrer')}
                      >
                        {t('ts.open')}
                      </Button>
                    </div>
                  </div>
                )}
              </div>
              <div className="text-xs text-slate-400">
                {t('ts.noKeyQ')}
                <a
                  href="https://login.tailscale.com/admin/settings/keys"
                  target="_blank"
                  rel="noreferrer"
                  className="ml-1 text-brand-500 hover:underline"
                >
                  {t('ts.openKeysPage')}
                </a>
              </div>
            </div>
          )}
        </Card>
      </div>

      {enrolled && (
        <Card title={t('ts.settingsCard')} icon={<Globe size={17} />}>
          <div className="grid gap-4 lg:grid-cols-2">
            <Field label="Hostname" hint={t('ts.hostHint')}>
              <Input value={hostname} onChange={(e) => setHostname(e.target.value)} />
            </Field>
            <Field label="Advertise routes" hint={t('ts.routesHint')}>
              <Input
                value={routes}
                onChange={(e) => setRoutes(e.target.value)}
                placeholder="192.168.0.0/24, 10.0.0.0/8"
              />
            </Field>
            <Field label={t('ts.keepAwake')} inline hint={t('ts.keepAwakeHint')}>
              <Toggle checked={holdWake} onChange={setHoldWake} disabled={updating} />
            </Field>
            <Field label="Tailscale SSH" inline hint={t('ts.sshHint')}>
              <Toggle checked={ssh} onChange={setSsh} disabled={updating} />
            </Field>
          </div>
          <div className="mt-4 flex items-center gap-3">
            <Button
              icon={<Save size={14} />}
              loading={busy === 'config'}
              disabled={updating}
              onClick={saveConfig}
            >
              {t('common.save')}
            </Button>
            <span className="text-xs text-slate-400">{t('ts.curRoutes', { routes: routeSummary })}</span>
          </div>
        </Card>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        <Card title={t('ts.installUpdateBtn')} icon={<Download size={17} />}>
          <div className="space-y-3">
            <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500 dark:text-slate-400">
              <Badge tone={installed ? 'green' : 'slate'}>{installed ? t('common.installed') : t('common.notInstalled')}</Badge>
              {status?.client_version && <span>{t('common.running')} {status.client_version}</span>}
              {status?.pinned_version && <span>{t('ts.pinnedSub', { ver: status.pinned_version })}</span>}
              {release && <Badge tone="brand">{release.version}</Badge>}
            </div>
            <div className="flex flex-wrap items-end gap-2">
              <Button
                size="sm"
                variant="secondary"
                icon={<RefreshCw size={13} />}
                loading={releaseBusy}
                onClick={checkRelease}
              >
                {t('ts.checkLatest')}
              </Button>
              {release && (
                <Button
                  size="sm"
                  variant="ghost"
                  icon={<Download size={13} />}
                  onClick={() => {
                    setUpdateVersion(release.version)
                    setUpdateSha(release.sha256)
                  }}
                >
                  {t('ts.fillLatest')}
                </Button>
              )}
            </div>
            <div className="grid gap-2 sm:grid-cols-2">
              <Field label="Version" hint={t('ts.verHint')}>
                <Input
                  value={updateVersion}
                  onChange={(e) => setUpdateVersion(e.target.value)}
                  placeholder="1.98.9"
                  disabled={updating}
                />
              </Field>
              <Field label="SHA256" hint={t('ts.shaHint')}>
                <Input
                  value={updateSha}
                  onChange={(e) => setUpdateSha(e.target.value)}
                  placeholder={t('ts.shaPh')}
                  className="font-mono text-[11px]"
                  disabled={updating}
                />
              </Field>
            </div>
            <Button
              icon={<Download size={14} />}
              loading={busy === 'update' || updating}
              disabled={updating || !updateVersion || !updateSha}
              onClick={confirmInstallUpdate}
            >
              {installed ? t('ts.installUpdateBtn') : t('ts.installBtn')}
            </Button>
            {updating && (
              <div className="flex items-center gap-2 text-xs text-amber-500">
                <Spinner text={t('ts.dlInstalling')} />
              </div>
            )}
            {status?.last_update && (
              <div className="rounded-xl bg-slate-50 px-3 py-2 text-xs text-slate-500 dark:bg-white/5 dark:text-slate-400">
                <div className="flex items-center gap-1.5">
                  {status.last_update.ok ? (
                    <CheckCircle2 size={14} className="text-emerald-500" />
                  ) : (
                    <XCircle size={14} className="text-red-500" />
                  )}
                  {t('ts.lastUpdate', { ver: status.last_update.version })}
                  {status.last_update.finished_at ? ` · ${fmtTime(status.last_update.finished_at, true)}` : ''}
                </div>
                {status.last_update.error && (
                  <div className="mt-1 break-all text-red-500">{status.last_update.error}</div>
                )}
              </div>
            )}
            <p className="text-xs text-slate-400">
              {t('ts.updateNote')}
            </p>
          </div>
        </Card>

        <Card title={t('ts.devInfoCard')} icon={<Globe size={17} />}>
          <dl className="divide-y divide-slate-100 dark:divide-white/5">
            <KV k="Backend" v={status?.backend_state ?? '--'} mono />
            <KV k="Hostname" v={status?.hostname ?? '--'} mono />
            <KV k="Advertise" v={routeSummary} mono />
            <KV k="Tailscale SSH" v={status?.tailscale_ssh ? t('common.enabled') : t('common.disabled')} />
            <KV k="Wakelock" v={status?.wakelock_held ? t('ts.held') : status?.hold_wakelock ? t('ts.reqFailed') : t('ts.notReq')} />
            <KV k="Pinned version" v={status?.pinned_version || '--'} mono />
          </dl>
          {status?.state === 'pending_approval' && (
            <div className="mt-3 rounded-xl bg-amber-50 px-3 py-2 text-xs text-amber-700 dark:bg-amber-500/10 dark:text-amber-300">
              {t('ts.pendingApprovalMsg')}
              <a
                href="https://login.tailscale.com/admin/machines"
                target="_blank"
                rel="noreferrer"
                className="ml-1 underline"
              >
                {t('ts.openMachines')}
              </a>
            </div>
          )}
        </Card>
      </div>

      <ConfirmModal
        open={confirmDisable}
        onClose={() => setConfirmDisable(false)}
        onConfirm={disable}
        title={t('ts.disableTitle')}
        confirmText={t('common.disable')}
        danger
        loading={busy === 'disable'}
        message={t('ts.disableMsg')}
      />

      <ConfirmModal
        open={confirmLogout}
        onClose={() => setConfirmLogout(false)}
        onConfirm={logout}
        title={t('ts.logoutTitle')}
        confirmText={t('ts.signOut')}
        danger
        loading={busy === 'logout'}
        message={t('ts.logoutMsg')}
      />

      <ConfirmModal
        open={confirmUpdate}
        onClose={() => setConfirmUpdate(false)}
        onConfirm={installUpdate}
        title={installed ? t('ts.updateTitle') : t('ts.updateNewTitle')}
        confirmText={installed ? t('ts.updateStart') : t('ts.installStart')}
        danger={enabled}
        loading={busy === 'update'}
        message={
          <div className="space-y-2">
            <p>{t('ts.updateBody', { ver: updateVersion || '?' })}</p>
            {enabled && <p>{t('ts.updateWarn')}</p>}
          </div>
        }
      />
    </div>
  )
}
