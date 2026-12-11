import { useEffect, useState } from 'react'
import {
  Globe,
  Network,
  Shield,
  KeyRound,
  Gauge,
  ListFilter,
  Plus,
  Trash2,
  Save,
  Database,
  Cloud,
  ShieldCheck,
  X,
} from 'lucide-react'
import { api } from '../lib/api'
import { useAsync } from '../lib/hooks'
import { num0 } from '../lib/format'
import { useI18n } from '../i18n'
import {
  Card,
  KV,
  Badge,
  Button,
  Field,
  Input,
  Select,
  Toggle,
  Modal,
  ConfirmModal,
  Tabs,
  Spinner,
  ErrorBox,
  EmptyState,
  PageHeader,
  toast,
} from '../components/ui'

/* ---------- 工具 ---------- */

/** API 里开关值可能是 "1"/1/true/"on"/"enable" */
function asBool(v: unknown): boolean {
  if (typeof v === 'boolean') return v
  if (typeof v === 'number') return v !== 0
  const s = String(v ?? '').toLowerCase()
  return s === '1' || s === 'true' || s === 'on' || s === 'enable'
}

function isIPv4(s: string): boolean {
  const parts = s.split('.')
  return parts.length === 4 && parts.every((p) => /^\d{1,3}$/.test(p) && Number(p) <= 255)
}

function TabBody({ q, children }: { q: { loading: boolean; error: string | null; data: any; refresh: () => void }; children: React.ReactNode }) {
  if (q.loading && !q.data) {
    return (
      <Card>
        <Spinner />
      </Card>
    )
  }
  if (q.error && !q.data) {
    return (
      <Card>
        <ErrorBox error={q.error} onRetry={q.refresh} />
      </Card>
    )
  }
  return <>{children}</>
}

/* ---------- DNS ---------- */

function DnsTab() {
  const { t } = useI18n()
  const dns = useAsync(() => api.get('/api/router/dns'), [])
  const doh = useAsync(() => api.get('/api/doh/status'), [])
  const cache = useAsync(() => api.get('/api/doh/cache'), [])

  const [mode, setMode] = useState<'auto' | 'manual'>('auto')
  const [servers, setServers] = useState<string[]>([])
  const [newIp, setNewIp] = useState('')
  const [savingDns, setSavingDns] = useState(false)

  const [upstream, setUpstream] = useState('')
  const [timeoutMs, setTimeoutMs] = useState('3000')
  const [cacheEnabled, setCacheEnabled] = useState(true)
  const [cacheMax, setCacheMax] = useState('512')
  const [savingDohCfg, setSavingDohCfg] = useState(false)
  const [dohBusy, setDohBusy] = useState(false)
  const [confirmDisable, setConfirmDisable] = useState(false)
  const [clearing, setClearing] = useState(false)

  useEffect(() => {
    if (dns.data) {
      setMode(dns.data.dns_mode === 'manual' ? 'manual' : 'auto')
      const list = [dns.data.prefer_dns_manual, dns.data.standby_dns_manual].filter(
        (s: unknown) => typeof s === 'string' && (s as string).length > 0,
      )
      setServers(list as string[])
    }
  }, [dns.data])

  useEffect(() => {
    const c = doh.data?.config
    if (c) {
      setUpstream(String(c.upstream_url ?? ''))
      setTimeoutMs(String(c.timeout_ms ?? 3000))
      setCacheEnabled(c.cache_enabled !== false)
      setCacheMax(String(c.cache_max_entries ?? 512))
    }
  }, [doh.data])

  const addServer = () => {
    const ip = newIp.trim()
    if (!isIPv4(ip)) {
      toast.error(t('router.badIpv4'))
      return
    }
    if (servers.includes(ip)) {
      toast.error(t('router.dnsDup'))
      return
    }
    if (servers.length >= 2) {
      toast.error(t('router.dnsMax2'))
      return
    }
    setServers([...servers, ip])
    setNewIp('')
  }

  const saveDns = async () => {
    if (mode === 'manual' && servers.length === 0) {
      toast.error(t('router.dnsNeed1'))
      return
    }
    setSavingDns(true)
    try {
      await api.put('/api/router/dns', {
        dns_mode: mode,
        prefer_dns_manual: mode === 'manual' ? servers[0] ?? '' : '',
        standby_dns_manual: mode === 'manual' ? servers[1] ?? '' : '',
      })
      toast.success(t('router.dnsSaved'))
      dns.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setSavingDns(false)
    }
  }

  const setDoh = async (enable: boolean) => {
    setDohBusy(true)
    try {
      await api.post(enable ? '/api/doh/enable' : '/api/doh/disable')
      toast.success(enable ? t('router.dohOn') : t('router.dohOff'))
      doh.refresh()
      if (enable) cache.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setDohBusy(false)
      setConfirmDisable(false)
    }
  }

  const saveDohCfg = async () => {
    if (!upstream.trim()) {
      toast.error(t('router.dohNeedUrl'))
      return
    }
    setSavingDohCfg(true)
    try {
      await api.put('/api/doh/config', {
        upstream_url: upstream.trim(),
        timeout_ms: num0(timeoutMs),
        cache_enabled: cacheEnabled,
        cache_max_entries: num0(cacheMax),
      })
      toast.success(t('router.dohSaved'))
      doh.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setSavingDohCfg(false)
    }
  }

  const clearCache = async () => {
    setClearing(true)
    try {
      await api.post('/api/doh/cache/clear')
      toast.success(t('router.dohCacheCleared'))
      cache.refresh()
      doh.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setClearing(false)
    }
  }

  const running = doh.data?.running === true
  const stats = doh.data?.stats
  const hits = num0(stats?.cache_hits)
  const misses = num0(stats?.cache_misses)
  const hitRatio = hits + misses > 0 ? ((hits / (hits + misses)) * 100).toFixed(1) : '--'
  const cacheList: any[] = Array.isArray(cache.data) ? cache.data : []

  return (
    <div className="space-y-4">
      {/* DNS 服务器 */}
      <Card title={t('router.dnsCard')} icon={<Globe size={15} />}>
        <TabBody q={dns}>
          <div className="space-y-3">
            <Field label={t('router.dnsMode')}>
              <Select value={mode} onChange={(e) => setMode(e.target.value as 'auto' | 'manual')}>
                <option value="auto">{t('router.dnsAutoOpt')}</option>
                <option value="manual">{t('common.manual')}</option>
              </Select>
            </Field>

            {mode === 'manual' && (
              <div className="space-y-2">
                {servers.map((ip, i) => (
                  <div key={ip} className="flex items-center gap-2">
                    <span className="w-20 shrink-0 text-xs text-slate-400">{i === 0 ? t('router.dnsPrimary') : t('router.dnsSecondary')}</span>
                    <span className="tabular min-w-0 flex-1 truncate rounded-lg bg-slate-100 px-3 py-1.5 font-mono text-sm dark:bg-white/5">
                      {ip}
                    </span>
                    <Button size="sm" variant="ghost" icon={<X size={13} />} onClick={() => setServers(servers.filter((s) => s !== ip))}>
                      {t('common.delete')}
                    </Button>
                  </div>
                ))}
                {servers.length < 2 && (
                  <div className="flex items-center gap-2">
                    <Input
                      value={newIp}
                      onChange={(e) => setNewIp(e.target.value)}
                      placeholder="1.1.1.1"
                      className="font-mono"
                      onKeyDown={(e) => e.key === 'Enter' && addServer()}
                    />
                    <Button size="sm" variant="secondary" icon={<Plus size={13} />} onClick={addServer}>
                      {t('common.add')}
                    </Button>
                  </div>
                )}
                <p className="text-xs text-slate-400 dark:text-slate-500">{t('router.dnsMaxHint')}</p>
              </div>
            )}

            <div className="flex justify-end">
              <Button icon={<Save size={14} />} loading={savingDns} onClick={saveDns}>
                {t('common.save')}
              </Button>
            </div>
          </div>
        </TabBody>
      </Card>

      {/* DoH */}
      <Card
        title={t('router.dohCard')}
        icon={<Cloud size={15} />}
        extra={
          doh.data ? (
            running ? <Badge tone="green">{t('common.enabled')}</Badge> : <Badge tone="slate">{t('common.disabled')}</Badge>
          ) : undefined
        }
      >
        <TabBody q={doh}>
          <dl className="divide-y divide-slate-100 dark:divide-white/5">
            <KV k={t('router.dohListen')} v={doh.data?.config?.listen_addr} mono />
            <KV k={t('router.dohTotal')} v={<span className="tabular">{num0(stats?.queries_total)}</span>} />
            <KV k={t('router.dohHitRate')} v={<span className="tabular">{hitRatio}%</span>} />
            <KV k={t('router.dohEntries')} v={<span className="tabular">{num0(stats?.cache_entries)}</span>} />
          </dl>

          <div className="mt-3 grid gap-3 sm:grid-cols-2">
            <Field label={t('router.dohUpstream')} hint={t('router.dohUpstreamHint')}>
              <Input value={upstream} onChange={(e) => setUpstream(e.target.value)} className="font-mono" />
            </Field>
            <div className="grid grid-cols-2 gap-3">
              <Field label={t('router.dohTimeout')}>
                <Input value={timeoutMs} onChange={(e) => setTimeoutMs(e.target.value)} inputMode="numeric" />
              </Field>
              <Field label={t('router.dohMaxCache')}>
                <Input value={cacheMax} onChange={(e) => setCacheMax(e.target.value)} inputMode="numeric" />
              </Field>
            </div>
          </div>
          <Field label={t('router.dohEnableCache')} inline>
            <Toggle checked={cacheEnabled} onChange={setCacheEnabled} />
          </Field>

          <div className="mt-3 flex flex-wrap justify-end gap-2">
            <Button variant="secondary" icon={<Save size={14} />} loading={savingDohCfg} onClick={saveDohCfg}>
              {t('router.saveConfig')}
            </Button>
            {running ? (
              <Button variant="danger" loading={dohBusy} onClick={() => setConfirmDisable(true)}>
                {t('router.disableDoh')}
              </Button>
            ) : (
              <Button variant="success" icon={<ShieldCheck size={14} />} loading={dohBusy} onClick={() => setDoh(true)}>
                {t('router.enableDoh')}
              </Button>
            )}
          </div>
        </TabBody>
      </Card>

      {/* DoH 缓存 */}
      <Card
        title={t('router.dohCacheCard')}
        icon={<Database size={15} />}
        extra={
          <div className="flex items-center gap-2">
            <Badge tone="brand">{t('router.entriesCount', { n: cacheList.length })}</Badge>
            <Button size="sm" variant="secondary" icon={<Trash2 size={13} />} loading={clearing} onClick={clearCache}>
              {t('common.clear')}
            </Button>
          </div>
        }
      >
        {cacheList.length === 0 ? (
          <EmptyState text={t('router.noCache')} />
        ) : (
          <div className="max-h-64 overflow-y-auto">
            <table className="w-full text-sm">
              <thead>
                <tr className="text-left text-xs text-slate-400">
                  <th className="pb-2 font-medium">{t('router.colDomain')}</th>
                  <th className="w-16 pb-2 font-medium">{t('cells.colType')}</th>
                  <th className="w-20 pb-2 text-right font-medium">{t('router.colTtl')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-white/5">
                {cacheList.map((e: any, i: number) => (
                  <tr key={`${e.domain}-${e.type_id}-${i}`}>
                    <td className="max-w-0 truncate py-2 pr-2 font-mono text-xs">{e.domain}</td>
                    <td className="py-2 pr-2">
                      <Badge tone="blue">{e.type}</Badge>
                    </td>
                    <td className="tabular py-2 text-right text-xs text-slate-400">{e.ttl}s</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>

      <ConfirmModal
        open={confirmDisable}
        onClose={() => setConfirmDisable(false)}
        onConfirm={() => setDoh(false)}
        title={t('router.dohDisTitle')}
        message={t('router.dohDisMsg')}
        loading={dohBusy}
        confirmText={t('common.disable')}
      />
    </div>
  )
}

/* ---------- LAN / DHCP ---------- */

function LanTab() {
  const { t } = useI18n()
  const q = useAsync(() => api.get('/api/router/lan'), [])
  const [ip, setIp] = useState('')
  const [netmask, setNetmask] = useState('')
  const [dhcpOn, setDhcpOn] = useState(true)
  const [start, setStart] = useState('')
  const [end, setEnd] = useState('')
  const [lease, setLease] = useState('')
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    if (q.data) {
      setIp(String(q.data.lan_ipaddr ?? ''))
      setNetmask(String(q.data.lan_netmask ?? ''))
      setDhcpOn(asBool(q.data.dhcp_enable))
      setStart(String(q.data.dhcp_start ?? ''))
      setEnd(String(q.data.dhcp_end ?? ''))
      setLease(String(q.data.dhcp_lease_time ?? ''))
    }
  }, [q.data])

  const save = async () => {
    if (!isIPv4(ip)) {
      toast.error(t('router.badLanIp'))
      return
    }
    if (!isIPv4(netmask)) {
      toast.error(t('router.badMask'))
      return
    }
    setSaving(true)
    try {
      await api.put('/api/router/lan', {
        lan_ipaddr: ip,
        lan_netmask: netmask,
        dhcp_enable: dhcpOn ? '1' : '0',
        dhcp_start: start,
        dhcp_end: end,
        dhcp_lease_time: lease,
      })
      toast.success(t('router.lanSaved'))
      q.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setSaving(false)
    }
  }

  return (
    <Card title={t('router.lanCard')} icon={<Network size={15} />}>
      <TabBody q={q}>
        <div className="space-y-3">
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label={t('router.lanIp')}>
              <Input value={ip} onChange={(e) => setIp(e.target.value)} className="font-mono" />
            </Field>
            <Field label={t('router.netmask')}>
              <Input value={netmask} onChange={(e) => setNetmask(e.target.value)} className="font-mono" />
            </Field>
          </div>
          <Field label={t('router.dhcpServer')} inline>
            <Toggle checked={dhcpOn} onChange={setDhcpOn} />
          </Field>
          {dhcpOn && (
            <div className="grid gap-3 sm:grid-cols-3">
              <Field label={t('router.dhcpStart')} hint={t('router.dhcpStartHint')}>
                <Input value={start} onChange={(e) => setStart(e.target.value)} inputMode="numeric" />
              </Field>
              <Field label={t('router.dhcpEnd')}>
                <Input value={end} onChange={(e) => setEnd(e.target.value)} className="font-mono" />
              </Field>
              <Field label={t('router.dhcpLease')} hint={t('router.dhcpLeaseHint')}>
                <Input value={lease} onChange={(e) => setLease(e.target.value)} />
              </Field>
            </div>
          )}
          <div className="flex justify-end">
            <Button icon={<Save size={14} />} loading={saving} onClick={save}>
              {t('common.save')}
            </Button>
          </div>
        </div>
      </TabBody>
    </Card>
  )
}

/* ---------- 防火墙 ---------- */

interface PfRule {
  id: string
  name: string
  protocol: string
  wan_port: string
  lan_ip: string
  lan_port: string
  enabled: boolean
}

function FirewallTab() {
  const { t } = useI18n()
  const fw = useAsync(() => api.get('/api/router/firewall'), [])
  const upnp = useAsync(() => api.get('/api/router/firewall/upnp'), [])
  const pf = useAsync(() => api.get('/api/router/firewall/port-forward'), [])
  const fr = useAsync(() => api.get('/api/router/firewall/filter-rules'), [])

  const [busy, setBusy] = useState<string | null>(null)
  const [dmzOn, setDmzOn] = useState(false)
  const [dmzIp, setDmzIp] = useState('')
  const [savingDmz, setSavingDmz] = useState(false)

  const [addOpen, setAddOpen] = useState(false)
  const [fName, setFName] = useState('')
  const [fProto, setFProto] = useState('tcp')
  const [fWanPort, setFWanPort] = useState('')
  const [fLanIp, setFLanIp] = useState('')
  const [fLanPort, setFLanPort] = useState('')
  const [adding, setAdding] = useState(false)
  const [deleting, setDeleting] = useState<string | null>(null)

  useEffect(() => {
    if (fw.data) {
      setDmzOn(asBool(fw.data.dmz_enabled))
      setDmzIp(String(fw.data.dmz_ip ?? ''))
    }
  }, [fw.data])

  const act = async (key: string, path: string, body: unknown, okMsg: string, patch?: Record<string, unknown>) => {
    setBusy(key)
    try {
      await api.put(path, body)
      if (patch && fw.data) fw.setData({ ...fw.data, ...patch })
      toast.success(okMsg)
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const saveDmz = async () => {
    if (dmzOn && !isIPv4(dmzIp)) {
      toast.error(t('router.badDmzIp'))
      return
    }
    setSavingDmz(true)
    try {
      await api.put('/api/router/firewall/dmz', { dmz_enabled: dmzOn ? '1' : '0', dmz_ip: dmzIp })
      if (fw.data) fw.setData({ ...fw.data, dmz_enabled: dmzOn ? '1' : '0', dmz_ip: dmzIp })
      toast.success(t('router.dmzSaved'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setSavingDmz(false)
    }
  }

  const toggleUpnp = async (v: boolean) => {
    setBusy('upnp')
    try {
      await api.put('/api/router/firewall/upnp', { upnp_switch: v ? '1' : '0' })
      if (upnp.data) upnp.setData({ ...upnp.data, upnp_switch: v ? '1' : '0' })
      toast.success(v ? t('router.upnpOn') : t('router.upnpOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const togglePfSwitch = async (v: boolean) => {
    setBusy('pf')
    try {
      await api.put('/api/router/firewall/port-forward/switch', { port_forward_switch: v ? '1' : '0' })
      if (fw.data) fw.setData({ ...fw.data, port_forward_switch: v ? '1' : '0' })
      toast.success(v ? t('router.pfOn') : t('router.pfOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const addRule = async () => {
    if (!fName.trim()) {
      toast.error(t('sms.needRuleName'))
      return
    }
    if (!fWanPort.trim() || !fLanPort.trim()) {
      toast.error(t('router.pfNeedPort'))
      return
    }
    if (!isIPv4(fLanIp)) {
      toast.error(t('router.pfBadIp'))
      return
    }
    setAdding(true)
    try {
      await api.post('/api/router/firewall/port-forward', {
        action: 'add',
        name: fName.trim(),
        protocol: fProto,
        wan_port: fWanPort.trim(),
        lan_ip: fLanIp.trim(),
        lan_port: fLanPort.trim(),
        enabled: '1',
      })
      toast.success(t('router.pfAdded'))
      setAddOpen(false)
      setFName(''); setFWanPort(''); setFLanIp(''); setFLanPort('')
      pf.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setAdding(false)
    }
  }

  const delRule = async (rule: PfRule) => {
    setDeleting(rule.id)
    try {
      await api.post('/api/router/firewall/port-forward', { action: 'delete', id: rule.id })
      toast.success(t('router.pfDeleted', { name: rule.name }))
      pf.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setDeleting(null)
    }
  }

  const pfRules: PfRule[] = (pf.data?.rule_list ?? []).map((r: any, i: number) => ({
    id: String(r.id ?? i),
    name: String(r.name ?? ''),
    protocol: String(r.protocol ?? ''),
    wan_port: String(r.wan_port ?? ''),
    lan_ip: String(r.lan_ip ?? ''),
    lan_port: String(r.lan_port ?? ''),
    enabled: asBool(r.enabled),
  }))
  const filterRules: any[] = fr.data?.rule_list ?? []

  return (
    <div className="space-y-4">
      {/* 基本设置 */}
      <Card title={t('router.fwCard')} icon={<Shield size={15} />}>
        <TabBody q={fw}>
          <div className="divide-y divide-slate-100 dark:divide-white/5">
            <Field label={t('router.fwSwitch')} inline>
              <Toggle
                checked={asBool(fw.data?.firewall_switch)}
                loading={busy === 'fw'}
                onChange={(v) =>
                  act('fw', '/api/router/firewall/switch', { firewall_switch: v ? '1' : '0' }, v ? t('router.fwOnToast') : t('router.fwOffToast'), { firewall_switch: v ? '1' : '0' })
                }
              />
            </Field>
            <Field label={t('router.fwLevel')} inline>
              <Select
                className="w-32"
                value={String(fw.data?.firewall_level ?? 'medium')}
                disabled={busy === 'level'}
                onChange={(e) =>
                  act('level', '/api/router/firewall/level', { firewall_level: e.target.value }, t('router.fwLevelToast'), { firewall_level: e.target.value })
                }
              >
                <option value="low">{t('router.levelLow')}</option>
                <option value="medium">{t('router.levelMed')}</option>
                <option value="high">{t('router.levelHigh')}</option>
              </Select>
            </Field>
            <Field label="NAT" inline>
              <Toggle
                checked={asBool(fw.data?.nat_switch)}
                loading={busy === 'nat'}
                onChange={(v) =>
                  act('nat', '/api/router/firewall/nat', { nat_switch: v ? '1' : '0' }, v ? t('router.natOn') : t('router.natOff'), { nat_switch: v ? '1' : '0' })
                }
              />
            </Field>
            <Field label="UPnP" inline>
              <Toggle checked={asBool(upnp.data?.upnp_switch)} loading={busy === 'upnp'} onChange={toggleUpnp} />
            </Field>
          </div>

          <div className="mt-3 rounded-xl bg-slate-50 p-3 dark:bg-white/5">
            <Field label={t('router.dmzHost')} inline>
              <Toggle checked={dmzOn} onChange={setDmzOn} />
            </Field>
            {dmzOn && (
              <div className="mt-2">
                <Field label={t('router.dmzIp')} hint={t('router.dmzHint')}>
                  <Input value={dmzIp} onChange={(e) => setDmzIp(e.target.value)} className="font-mono" placeholder="192.168.0.x" />
                </Field>
              </div>
            )}
            <div className="mt-2 flex justify-end">
              <Button size="sm" variant="secondary" icon={<Save size={13} />} loading={savingDmz} onClick={saveDmz}>
                {t('router.saveDmz')}
              </Button>
            </div>
          </div>
        </TabBody>
      </Card>

      {/* 端口转发 */}
      <Card
        title={t('router.pfCard')}
        icon={<Shield size={15} />}
        extra={
          <div className="flex items-center gap-2">
            <Toggle checked={asBool(fw.data?.port_forward_switch)} loading={busy === 'pf'} onChange={togglePfSwitch} />
            <Button size="sm" icon={<Plus size={13} />} onClick={() => setAddOpen(true)}>
              {t('common.add')}
            </Button>
          </div>
        }
      >
        {pfRules.length === 0 ? (
          <EmptyState text={t('router.noPf')} />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead>
                <tr className="text-left text-xs text-slate-400">
                  <th className="pb-2 font-medium">{t('router.colName')}</th>
                  <th className="pb-2 font-medium">{t('router.colProto')}</th>
                  <th className="pb-2 font-medium">{t('router.colExtPort')}</th>
                  <th className="pb-2 font-medium">{t('router.colIntIp')}</th>
                  <th className="pb-2 font-medium">{t('router.colIntPort')}</th>
                  <th className="pb-2 font-medium">{t('router.colState')}</th>
                  <th className="pb-2 text-right font-medium">{t('cells.colAction')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-white/5">
                {pfRules.map((r) => (
                  <tr key={r.id}>
                    <td className="max-w-0 truncate py-2 pr-2 font-medium">{r.name || '--'}</td>
                    <td className="py-2 pr-2 uppercase">{r.protocol}</td>
                    <td className="tabular py-2 pr-2">{r.wan_port}</td>
                    <td className="tabular py-2 pr-2 font-mono text-xs">{r.lan_ip}</td>
                    <td className="tabular py-2 pr-2">{r.lan_port}</td>
                    <td className="py-2 pr-2">{r.enabled ? <Badge tone="green">{t('common.enabled')}</Badge> : <Badge tone="slate">{t('common.disabled')}</Badge>}</td>
                    <td className="py-2 text-right">
                      <Button size="sm" variant="ghost" icon={<Trash2 size={13} />} loading={deleting === r.id} onClick={() => delRule(r)}>
                        {t('common.delete')}
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>

      {/* 过滤规则（只读） */}
      <Card title={t('router.filterRulesCard')} icon={<ListFilter size={15} />} extra={<Badge tone="slate">{t('router.readOnly')}</Badge>}>
        {filterRules.length === 0 ? (
          <EmptyState text={t('router.noFilterRules')} />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead>
                <tr className="text-left text-xs text-slate-400">
                  <th className="pb-2 font-medium">{t('router.colSrcMac')}</th>
                  <th className="pb-2 font-medium">{t('router.colSrcIp')}</th>
                  <th className="pb-2 font-medium">{t('router.colSrcPort')}</th>
                  <th className="pb-2 font-medium">{t('router.colDstIp')}</th>
                  <th className="pb-2 font-medium">{t('router.colDstPort')}</th>
                  <th className="pb-2 font-medium">{t('router.colProto')}</th>
                  <th className="pb-2 font-medium">{t('router.colState')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-white/5">
                {filterRules.map((r: any, i: number) => (
                  <tr key={String(r.id ?? i)}>
                    <td className="tabular max-w-0 truncate py-2 pr-2 font-mono text-xs">{r.src_mac || '--'}</td>
                    <td className="tabular py-2 pr-2 font-mono text-xs">{r.src_ip || '--'}</td>
                    <td className="tabular py-2 pr-2">{r.src_port || '--'}</td>
                    <td className="tabular py-2 pr-2 font-mono text-xs">{r.dest_ip || '--'}</td>
                    <td className="tabular py-2 pr-2">{r.dest_port || '--'}</td>
                    <td className="py-2 pr-2 uppercase">{r.protocol || '--'}</td>
                    <td className="py-2">{asBool(r.enabled) ? <Badge tone="green">{t('common.enabled')}</Badge> : <Badge tone="slate">{t('common.disabled')}</Badge>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>

      {/* 添加端口转发 */}
      <Modal
        open={addOpen}
        onClose={() => setAddOpen(false)}
        title={t('router.addPfTitle')}
        footer={
          <>
            <Button variant="secondary" onClick={() => setAddOpen(false)}>
              {t('common.cancel')}
            </Button>
            <Button loading={adding} onClick={addRule}>
              {t('common.add')}
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <Field label={t('sms.ruleName')}>
            <Input value={fName} onChange={(e) => setFName(e.target.value)} placeholder={t('router.ruleNamePh')} />
          </Field>
          <Field label={t('router.colProto')}>
            <Select value={fProto} onChange={(e) => setFProto(e.target.value)}>
              <option value="tcp">TCP</option>
              <option value="udp">UDP</option>
              <option value="tcp+udp">TCP + UDP</option>
            </Select>
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label={t('router.colExtPort')}>
              <Input value={fWanPort} onChange={(e) => setFWanPort(e.target.value)} inputMode="numeric" placeholder="8080" />
            </Field>
            <Field label={t('router.colIntPort')}>
              <Input value={fLanPort} onChange={(e) => setFLanPort(e.target.value)} inputMode="numeric" placeholder="80" />
            </Field>
          </div>
          <Field label={t('router.colIntIp')}>
            <Input value={fLanIp} onChange={(e) => setFLanIp(e.target.value)} className="font-mono" placeholder="192.168.0.x" />
          </Field>
        </div>
      </Modal>
    </div>
  )
}

/* ---------- VPN 透传 ---------- */

function VpnTab() {
  const { t } = useI18n()
  const q = useAsync(() => api.get('/api/router/vpn'), [])
  const [busy, setBusy] = useState<string | null>(null)

  const items = [
    { key: 'ipsec_passthrough', label: t('router.vpnIpsec'), desc: t('router.vpnIpsecDesc') },
    { key: 'pptp_passthrough', label: t('router.vpnPptp'), desc: t('router.vpnPptpDesc') },
    { key: 'l2tp_passthrough', label: t('router.vpnL2tp'), desc: t('router.vpnL2tpDesc') },
  ] as const

  const toggle = async (key: (typeof items)[number]['key'], v: boolean) => {
    const cur = {
      ipsec_passthrough: asBool(q.data?.ipsec_passthrough),
      pptp_passthrough: asBool(q.data?.pptp_passthrough),
      l2tp_passthrough: asBool(q.data?.l2tp_passthrough),
    }
    cur[key] = v
    setBusy(key)
    try {
      await api.put('/api/router/vpn', {
        ipsec_passthrough: cur.ipsec_passthrough ? '1' : '0',
        pptp_passthrough: cur.pptp_passthrough ? '1' : '0',
        l2tp_passthrough: cur.l2tp_passthrough ? '1' : '0',
      })
      if (q.data) q.setData({ ...q.data, [key]: v ? '1' : '0' })
      toast.success(t('router.vpnSaved'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  return (
    <Card title={t('router.tabVpn')} icon={<KeyRound size={15} />}>
      <TabBody q={q}>
        <div className="divide-y divide-slate-100 dark:divide-white/5">
          {items.map((it) => (
            <div key={it.key} className="flex items-center justify-between gap-3 py-2.5">
              <div>
                <div className="text-sm text-slate-700 dark:text-slate-200">{it.label}</div>
                <div className="text-xs text-slate-400 dark:text-slate-500">{it.desc}</div>
              </div>
              <Toggle checked={asBool(q.data?.[it.key])} loading={busy === it.key} onChange={(v) => toggle(it.key, v)} />
            </div>
          ))}
        </div>
      </TabBody>
    </Card>
  )
}

/* ---------- QoS ---------- */

function QosTab() {
  const { t } = useI18n()
  const q = useAsync(() => api.get('/api/router/qos'), [])
  const [busy, setBusy] = useState(false)
  const [saving, setSaving] = useState(false)
  const [up, setUp] = useState('')
  const [down, setDown] = useState('')

  const hasUp = q.data != null && 'upstream_bandwidth' in q.data
  const hasDown = q.data != null && 'downstream_bandwidth' in q.data

  useEffect(() => {
    if (q.data) {
      setUp(String(q.data.upstream_bandwidth ?? ''))
      setDown(String(q.data.downstream_bandwidth ?? ''))
    }
  }, [q.data])

  const toggle = async (v: boolean) => {
    setBusy(true)
    try {
      await api.put('/api/router/qos', { qos_switch: v ? '1' : '0' })
      if (q.data) q.setData({ ...q.data, qos_switch: v ? '1' : '0' })
      toast.success(v ? t('router.qosOn') : t('router.qosOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(false)
    }
  }

  const save = async () => {
    setSaving(true)
    try {
      await api.put('/api/router/qos', {
        qos_switch: asBool(q.data?.qos_switch) ? '1' : '0',
        ...(hasUp ? { upstream_bandwidth: up } : {}),
        ...(hasDown ? { downstream_bandwidth: down } : {}),
      })
      toast.success(t('router.qosSaved'))
      q.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setSaving(false)
    }
  }

  return (
    <Card title={t('router.qosCard')} icon={<Gauge size={15} />}>
      <TabBody q={q}>
        <Field label={t('router.enableQos')} inline>
          <Toggle checked={asBool(q.data?.qos_switch)} loading={busy} onChange={toggle} />
        </Field>
        {hasUp || hasDown ? (
          <div className="mt-3 space-y-3">
            <div className="grid gap-3 sm:grid-cols-2">
              {hasUp && (
                <Field label={t('router.upBw')} hint={t('router.bwHint')}>
                  <Input value={up} onChange={(e) => setUp(e.target.value)} inputMode="numeric" />
                </Field>
              )}
              {hasDown && (
                <Field label={t('router.downBw')} hint={t('router.bwHint')}>
                  <Input value={down} onChange={(e) => setDown(e.target.value)} inputMode="numeric" />
                </Field>
              )}
            </div>
            <div className="flex justify-end">
              <Button icon={<Save size={14} />} loading={saving} onClick={save}>
                {t('common.save')}
              </Button>
            </div>
          </div>
        ) : (
          <p className="mt-2 text-xs text-slate-400 dark:text-slate-500">{t('router.qosSwitchOnly')}</p>
        )}
      </TabBody>
    </Card>
  )
}

/* ---------- 域名过滤（遥测屏蔽） ---------- */

const TELEMETRY_DOMAINS = [
  'dclient.ztems.com',
  'dconfig.ztems.com',
  'iot.ztems.com',
  'mcs-cloud.ztems.com',
  'update.ztems.com',
]

function DomainFilterTab() {
  const { t } = useI18n()
  const q = useAsync(() => api.get('/api/router/domain-filter'), [])
  const [newDomain, setNewDomain] = useState('')
  const [busy, setBusy] = useState<string | null>(null)

  const enabled = asBool(q.data?.enable)
  const mode = String(q.data?.mode ?? q.data?.filter_mode ?? 'blacklist')
  const rules: { id: string; domain: string; enabled: boolean }[] = (q.data?.rule_list ?? []).map(
    (r: any, i: number) => ({
      id: String(r.id ?? i),
      domain: String(r.domain ?? ''),
      enabled: asBool(r.enabled),
    }),
  )

  const toggleEnable = async (v: boolean) => {
    setBusy('enable')
    try {
      await api.put('/api/router/domain-filter', { enable: v ? '1' : '0' })
      if (q.data) q.setData({ ...q.data, enable: v ? '1' : '0' })
      toast.success(v ? t('router.dfOn') : t('router.dfOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const changeMode = async (v: string) => {
    setBusy('mode')
    try {
      await api.put('/api/router/domain-filter', { mode: v })
      if (q.data) q.setData({ ...q.data, mode: v })
      toast.success(v === 'blacklist' ? t('router.dfBlacklistToast') : t('router.dfWhitelistToast'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const addDomain = async (domain: string) => {
    const d = domain.trim().toLowerCase()
    if (!d) {
      toast.error(t('router.enterDomain'))
      return false
    }
    if (!/^[a-z0-9.-]+\.[a-z]{2,}$/.test(d)) {
      toast.error(t('router.badDomain'))
      return false
    }
    if (rules.some((r) => r.domain === d)) {
      toast.error(t('router.domainDup'))
      return false
    }
    setBusy('add')
    try {
      await api.put('/api/router/domain-filter', { action: 'add', domain: d, enabled: '1' })
      toast.success(t('router.domainAdded', { domain: d }))
      q.refresh()
      return true
    } catch (e: any) {
      toast.error(e.message)
      return false
    } finally {
      setBusy(null)
    }
  }

  const removeDomain = async (rule: { id: string; domain: string }) => {
    setBusy(rule.id)
    try {
      await api.put('/api/router/domain-filter', { action: 'delete', id: rule.id })
      toast.success(t('router.domainRemoved', { domain: rule.domain }))
      q.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const blockAllTelemetry = async () => {
    const existing = new Set(rules.map((r) => r.domain))
    const missing = TELEMETRY_DOMAINS.filter((d) => !existing.has(d))
    if (missing.length === 0) {
      toast.info(t('router.telemetryAllPresent'))
      return
    }
    setBusy('telemetry')
    let added = 0
    for (const d of missing) {
      try {
        await api.put('/api/router/domain-filter', { action: 'add', domain: d, enabled: '1' })
        added++
      } catch {
        /* 单个失败继续 */
      }
    }
    setBusy(null)
    if (added > 0) toast.success(t('router.telemetryBlocked', { n: added }))
    q.refresh()
  }

  return (
    <div className="space-y-4">
      <Card title={t('router.dfCard')} icon={<ListFilter size={15} />}>
        <TabBody q={q}>
          <div className="divide-y divide-slate-100 dark:divide-white/5">
            <Field label={t('router.enableDf')} inline>
              <Toggle checked={enabled} loading={busy === 'enable'} onChange={toggleEnable} />
            </Field>
            <Field label={t('router.filterMode')} inline>
              <Select className="w-36" value={mode} disabled={busy === 'mode'} onChange={(e) => changeMode(e.target.value)}>
                <option value="blacklist">{t('router.blacklist')}</option>
                <option value="whitelist">{t('router.whitelist')}</option>
              </Select>
            </Field>
          </div>
          <p className="mt-2 text-xs text-slate-400 dark:text-slate-500">
            {mode === 'whitelist' ? t('router.dfWhitelistDesc') : t('router.dfBlacklistDesc')}
          </p>

          <div className="mt-3 flex items-center gap-2">
            <Input
              value={newDomain}
              onChange={(e) => setNewDomain(e.target.value)}
              placeholder="example.com"
              className="font-mono"
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  addDomain(newDomain).then((ok) => ok && setNewDomain(''))
                }
              }}
            />
            <Button
              size="sm"
              variant="secondary"
              icon={<Plus size={13} />}
              loading={busy === 'add'}
              onClick={() => addDomain(newDomain).then((ok) => ok && setNewDomain(''))}
            >
              {t('common.add')}
            </Button>
          </div>

          {rules.length === 0 ? (
            <EmptyState text={t('router.noDomains')} />
          ) : (
            <div className="mt-3 flex flex-wrap gap-2">
              {rules.map((r) => (
                <span
                  key={r.id}
                  className="inline-flex items-center gap-1.5 rounded-full bg-slate-100 py-1 pl-3 pr-1.5 font-mono text-xs text-slate-700 dark:bg-white/10 dark:text-slate-200"
                >
                  {r.domain}
                  <button
                    type="button"
                    title={t('common.delete')}
                    disabled={busy === r.id}
                    onClick={() => removeDomain(r)}
                    className="rounded-full p-0.5 text-slate-400 transition-colors hover:bg-slate-300 hover:text-slate-600 disabled:opacity-50 dark:hover:bg-white/20 dark:hover:text-slate-200"
                  >
                    <X size={12} />
                  </button>
                </span>
              ))}
            </div>
          )}
        </TabBody>
      </Card>

      <Card
        title={t('router.telemetryCard')}
        icon={<Shield size={15} />}
        extra={
          <Button size="sm" variant="secondary" icon={<ShieldCheck size={13} />} loading={busy === 'telemetry'} onClick={blockAllTelemetry}>
            {t('router.blockAllTelemetry')}
          </Button>
        }
      >
        <p className="mb-2 text-xs text-slate-400 dark:text-slate-500">
          {t('router.telemetryDesc')}
        </p>
        <div className="flex flex-wrap gap-2">
          {TELEMETRY_DOMAINS.map((d) => {
            const blocked = rules.some((r) => r.domain === d)
            return (
              <button
                key={d}
                type="button"
                title={blocked ? t('router.inListHint') : t('router.addBlockHint')}
                onClick={() => !blocked && addDomain(d)}
                className={`rounded-full px-3 py-1 font-mono text-xs transition-colors ${
                  blocked
                    ? 'bg-emerald-100 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-400'
                    : 'bg-slate-100 text-slate-600 hover:bg-brand-100 hover:text-brand-700 dark:bg-white/10 dark:text-slate-300 dark:hover:bg-brand-500/15 dark:hover:text-brand-300'
                }`}
              >
                {blocked ? '✓ ' : '+ '}
                {d}
              </button>
            )
          })}
        </div>
      </Card>
    </div>
  )
}

/* ---------- 页面 ---------- */

export default function RouterPage() {
  const { t } = useI18n()
  const [tab, setTab] = useState('dns')
  return (
    <div className="space-y-4">
      <PageHeader title={t('router.title')} desc={t('router.desc')} />
      <Tabs
        active={tab}
        onChange={setTab}
        tabs={[
          { key: 'dns', label: t('router.tabDns'), icon: <Globe size={14} /> },
          { key: 'lan', label: t('router.tabLan'), icon: <Network size={14} /> },
          { key: 'firewall', label: t('router.tabFw'), icon: <Shield size={14} /> },
          { key: 'vpn', label: t('router.tabVpn'), icon: <KeyRound size={14} /> },
          { key: 'qos', label: t('router.tabQos'), icon: <Gauge size={14} /> },
          { key: 'filter', label: t('router.tabFilter'), icon: <ListFilter size={14} /> },
        ]}
      />
      {tab === 'dns' && <DnsTab />}
      {tab === 'lan' && <LanTab />}
      {tab === 'firewall' && <FirewallTab />}
      {tab === 'vpn' && <VpnTab />}
      {tab === 'qos' && <QosTab />}
      {tab === 'filter' && <DomainFilterTab />}
    </div>
  )
}
