import { useEffect, useMemo, useRef, useState } from 'react'
import {
  Signal as SignalIcon,
  Plane,
  RefreshCw,
  Search,
  Globe,
  Plus,
  Pencil,
  Trash2,
  Network as NetworkIcon,
  ListPlus,
} from 'lucide-react'
import { api, fetchAll } from '../lib/api'
import { useAsync, usePoll } from '../lib/hooks'
import { num } from '../lib/format'
import { useI18n, tGlobal } from '../i18n'
import {
  PageHeader,
  Tabs,
  Card,
  Badge,
  Button,
  Field,
  Input,
  Select,
  Toggle,
  Modal,
  ConfirmModal,
  Spinner,
  ErrorBox,
  EmptyState,
  KV,
  toast,
} from '../components/ui'

/* ---------- 工具 ---------- */

function str(v: unknown): string {
  return v == null ? '' : String(v)
}

function truthy(v: unknown): boolean {
  if (typeof v === 'string') return v === '1' || v.toLowerCase() === 'true' || v.toLowerCase() === 'on'
  if (typeof v === 'number') return v !== 0
  return v === true
}

/* ---------- 数据连接 ---------- */

function DataConnection() {
  const { t } = useI18n()
  const { data, error, loading, refresh } = useAsync(() =>
    fetchAll({
      wwan: () => api.get('/api/modem/data'),
      status: () => api.get('/api/modem/status'),
    }),
  )
  const [busy, setBusy] = useState<'data' | 'air' | 'online' | null>(null)
  const [confirmAir, setConfirmAir] = useState(false)

  const wwan = data?.wwan
  const operateMode = str(data?.status?.operate_mode)
  const airplane = operateMode !== '' && operateMode !== 'ONLINE'
  const dataEnabled = num(wwan?.enable) === 1
  const connectStatus = str(wwan?.connect_status)
  const connected = connectStatus.includes('connected')

  const setMobileData = async (v: boolean) => {
    setBusy('data')
    try {
      await api.put('/api/modem/data', {
        cid: 1,
        connect_mode: num(wwan?.connect_mode) ?? 1,
        roam_enable: num(wwan?.roam_enable) ?? 0,
        enable: v ? 1 : 0,
        ...(v ? {} : { connect_status: 'disconnected' }),
      })
      toast.success(v ? t('net.dataOnToast') : t('net.dataOffToast'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
      await refresh() // 回滚到设备真实状态
    } finally {
      setBusy(null)
    }
  }

  const setAirplane = async (v: boolean) => {
    setBusy('air')
    try {
      if (v) {
        await api.post('/api/modem/airplane', { operate_mode: 'LPM' })
        toast.success(t('net.airOnToast'))
      } else {
        await api.post('/api/modem/airplane', { operate_mode: 'ONLINE' })
        toast.info(t('net.airOffToast'))
      }
      setTimeout(() => refresh(), 3000)
      await refresh()
    } catch (e: any) {
      toast.error(v ? e.message : `${e.message}${t('net.airOffErrSuffix')}`)
      await refresh()
    } finally {
      setBusy(null)
    }
  }

  const goOnline = async () => {
    setBusy('online')
    try {
      await api.post('/api/modem/online')
      toast.success(t('net.reOnlineSent'))
      setTimeout(() => refresh(), 3000)
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  if (loading && !data) return <Spinner />
  if (error && !data) return <ErrorBox error={error} onRetry={refresh} />

  return (
    <div className="grid gap-3 lg:grid-cols-2">
      <Card title={t('net.tabData')} icon={<SignalIcon size={15} />}>
        <Field label={t('net.mobileData')} inline>
          <Toggle checked={dataEnabled} loading={busy === 'data'} onChange={setMobileData} />
        </Field>
        <Field label={t('net.airplaneMode')} inline>
          <Toggle
            checked={airplane}
            loading={busy === 'air'}
            onChange={(v) => (v ? setConfirmAir(true) : setAirplane(false))}
          />
        </Field>
        <dl className="mt-2 divide-y divide-slate-100 dark:divide-white/5">
          <KV
            k={t('net.connStatus')}
            v={
              connected ? (
                <Badge tone="green">{t('net.connected')}</Badge>
              ) : (
                <Badge tone={dataEnabled ? 'yellow' : 'slate'}>{connectStatus || t('net.disconnected')}</Badge>
              )
            }
          />
          <KV k={t('net.opMode')} v={operateMode || '--'} mono />
          <KV k={t('net.dialMode')} v={num(wwan?.connect_mode) === 0 ? t('net.dialManual') : t('net.dialAuto')} />
          <KV
            k={t('net.dataRoaming')}
            v={truthy(wwan?.roam_enable) ? <Badge tone="blue">{t('common.enabled')}</Badge> : t('common.off')}
          />
        </dl>
        <div className="mt-3">
          <Button
            variant="secondary"
            icon={<RefreshCw size={13} />}
            loading={busy === 'online'}
            onClick={goOnline}
          >
            {t('net.reconnect')}
          </Button>
        </div>
      </Card>

      <Card title={t('net.notes')} icon={<Plane size={15} />}>
        <ul className="list-inside list-disc space-y-2 text-sm text-slate-500 dark:text-slate-400">
          <li>{t('net.note1')}</li>
          <li>
            {t('net.note2')}
            <span className="text-amber-500">
              {t('net.note2Warn')}
            </span>
          </li>
          <li>{t('net.note3')}</li>
        </ul>
      </Card>

      <ConfirmModal
        open={confirmAir}
        onClose={() => setConfirmAir(false)}
        onConfirm={() => {
          setConfirmAir(false)
          setAirplane(true)
        }}
        title={t('net.airConfirmTitle')}
        danger
        confirmText={t('net.airConfirmBtn')}
        message={t('net.airConfirmMsg')}
      />
    </div>
  )
}

/* ---------- 网络模式 ---------- */

function netSelectOptions(t: (k: string, v?: any) => string) {
  return [
    { value: 'WL_AND_5G', label: t('net.modeOptAuto') },
    { value: 'LTE_AND_5G', label: t('net.modeOptNsa') },
    { value: 'Only_5G', label: t('net.modeOpt5g') },
    { value: 'Only_LTE', label: t('net.modeOptLte') },
    { value: 'WCDMA_AND_LTE', label: t('net.modeOpt4g3g') },
    { value: 'Only_WCDMA', label: t('net.modeOpt3g') },
  ]
}

function NetworkModeSection() {
  const { t } = useI18n()
  const { data, error, loading, refresh } = useAsync(() => api.get('/api/network/signal'))
  const [sel, setSel] = useState('')
  const [busy, setBusy] = useState(false)

  const current = str(data?.net_select)
  const options = useMemo(() => {
    const base = netSelectOptions(t)
    if (current && !base.some((o) => o.value === current)) {
      return [...base, { value: current, label: t('net.currentVal', { val: current }) }]
    }
    return base
  }, [current, t])

  useEffect(() => {
    if (current && !sel) setSel(current)
  }, [current, sel])

  const apply = async () => {
    if (!sel || sel === current) return
    setBusy(true)
    try {
      await api.put('/api/modem/network-mode', { net_select: sel })
      toast.success(t('net.modeSwitched'))
      setTimeout(() => refresh(), 4000)
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(false)
    }
  }

  if (loading && !data) return <Spinner />
  if (error && !data) return <ErrorBox error={error} onRetry={refresh} />

  return (
    <Card title={t('net.tabMode')} icon={<NetworkIcon size={15} />}>
      <div className="max-w-sm space-y-3">
        <Field label={t('net.prefNetType')} hint={t('net.modeHint')}>
          <Select value={sel} onChange={(e) => setSel(e.target.value)}>
            {options.map((o) => (
              <option key={o.value} value={o.value}>
                {o.label}
              </option>
            ))}
          </Select>
        </Field>
        <div className="flex items-center gap-2">
          <Button icon={<NetworkIcon size={13} />} loading={busy} disabled={!sel || sel === current} onClick={apply}>
            {t('common.apply')}
          </Button>
          {current && <Badge tone="brand">{t('net.currentBadge', { val: options.find((o) => o.value === current)?.label ?? current })}</Badge>}
        </div>
      </div>
    </Card>
  )
}

/* ---------- 运营商选择 ---------- */

interface Operator {
  name: string
  mccMnc: string
  rat: string
  status: string
}

function OperatorSection() {
  const { t } = useI18n()
  const [scanning, setScanning] = useState(false)
  const [operators, setOperators] = useState<Operator[] | null>(null)
  const [registering, setRegistering] = useState<string | null>(null)
  const [autoBusy, setAutoBusy] = useState(false)
  const scanAttempts = useRef(0)
  const regAttempts = useRef(0)

  const scan = async () => {
    setScanning(true)
    setOperators(null)
    scanAttempts.current = 0
    try {
      await api.post('/api/modem/scan')
      toast.info(t('net.opScanStart'))
    } catch (e: any) {
      toast.error(e.message)
      setScanning(false)
    }
  }

  // 轮询扫描状态
  usePoll(
    async () => {
      scanAttempts.current += 1
      try {
        const st = await api.get('/api/modem/scan/status')
        const s = str(st?.m_netselect_status).toLowerCase()
        if (s === 'done' || s === 'complete' || s === '2') {
          const r = await api.get('/api/modem/scan/results')
          const list = Array.isArray(r?.m_netselect_contents) ? r.m_netselect_contents : []
          setOperators(
            list.map((it: any) => ({
              name: str(it?.name) || str(it?.operator_name) || str(it?.mcc_mnc) || t('sig.unknownOp'),
              mccMnc: str(it?.mcc_mnc) || str(it?.plmn),
              rat: str(it?.rat) || '--',
              status: str(it?.status) || 'available',
            })),
          )
          setScanning(false)
          toast.success(t('net.opScanDone', { n: list.length }))
        } else if (scanAttempts.current >= 40) {
          setScanning(false)
          toast.error(t('net.opScanTimeout'))
        }
      } catch {
        if (scanAttempts.current >= 40) {
          setScanning(false)
          toast.error(t('net.opScanFail'))
        }
      }
    },
    3000,
    scanning,
  )

  const register = async (op: Operator) => {
    if (!op.mccMnc) {
      toast.error(t('net.opNoPlmn'))
      return
    }
    setRegistering(op.mccMnc)
    regAttempts.current = 0
    try {
      await api.post('/api/modem/register', { m_mcc_mnc: op.mccMnc, m_rat: op.rat })
      toast.info(t('net.opRegistering', { name: op.name }))
    } catch (e: any) {
      toast.error(e.message)
      setRegistering(null)
    }
  }

  // 轮询注册结果
  usePoll(
    async () => {
      regAttempts.current += 1
      try {
        const r = await api.get('/api/modem/register/result')
        const v = str(r?.m_netselect_result).toLowerCase()
        if (v === 'success' || v === '1') {
          toast.success(t('net.opRegOk'))
          setRegistering(null)
        } else if (v === 'fail' || v === '0') {
          toast.error(t('net.opRegFail'))
          setRegistering(null)
        } else if (regAttempts.current >= 20) {
          toast.error(t('net.opRegTimeout'))
          setRegistering(null)
        }
      } catch {
        if (regAttempts.current >= 20) setRegistering(null)
      }
    },
    3000,
    registering != null,
  )

  const restoreAuto = async () => {
    setAutoBusy(true)
    try {
      await api.put('/api/modem/network-mode', { net_select_mode: 'auto_select' })
      toast.success(t('net.opAutoRestored'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setAutoBusy(false)
    }
  }

  return (
    <Card
      title={t('net.tabOperator')}
      icon={<Globe size={15} />}
      extra={
        <div className="flex gap-2">
          <Button size="sm" variant="secondary" loading={autoBusy} onClick={restoreAuto}>
            {t('net.restoreAuto')}
          </Button>
          <Button size="sm" icon={<Search size={13} />} loading={scanning} onClick={scan}>
            {operators ? t('net.rescan') : t('net.scanOps')}
          </Button>
        </div>
      }
    >
      {scanning && (
        <div className="py-4">
          <Spinner text={t('net.scanningOps')} />
        </div>
      )}
      {!scanning && operators == null && (
        <EmptyState icon={<Search size={22} />} text={t('net.scanOpsEmptyHint')} />
      )}
      {!scanning && operators != null && operators.length === 0 && (
        <EmptyState text={t('net.noOpsFound')} />
      )}
      {!scanning && operators != null && operators.length > 0 && (
        <div className="space-y-2">
          {operators.map((op, i) => {
            const isCurrent = op.status === 'current'
            const isForbidden = op.status === 'forbidden'
            return (
              <div
                key={`${op.mccMnc}-${i}`}
                className="flex items-center gap-3 rounded-xl border border-slate-200/70 px-3 py-2.5 dark:border-white/5"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="truncate text-sm font-medium text-slate-800 dark:text-slate-100">
                      {op.name}
                    </span>
                    <Badge tone="blue">{op.rat}</Badge>
                    {isCurrent && <Badge tone="green">{t('net.opCurrent')}</Badge>}
                    {isForbidden && <Badge tone="red">{t('net.opForbidden')}</Badge>}
                  </div>
                  <div className="tabular mt-0.5 font-mono text-xs text-slate-400">
                    PLMN {op.mccMnc || '--'}
                  </div>
                </div>
                {!isCurrent && (
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={isForbidden || registering != null}
                    loading={registering === op.mccMnc}
                    onClick={() => register(op)}
                  >
                    {t('net.register')}
                  </Button>
                )}
              </div>
            )
          })}
          <p className="text-xs text-slate-400">
            {t('net.opFooterHint')}
          </p>
        </div>
      )}
    </Card>
  )
}

/* ---------- APN 管理 ---------- */

interface ApnProfile {
  id: string
  name: string
  apn: string
  pdpType: number
  authMode: number
  username: string
  password: string
  active: boolean
}

const EMPTY_PROFILE: ApnProfile = {
  id: '',
  name: '',
  apn: '',
  pdpType: 3,
  authMode: 0,
  username: '',
  password: '',
  active: false,
}

function parseProfiles(raw: any): ApnProfile[] {
  const list = Array.isArray(raw?.apnListArray) ? raw.apnListArray : []
  return list
    .map((it: any) => ({
      id: str(it?.profileId),
      name: str(it?.profilename),
      apn: str(it?.wanapn),
      pdpType: num(it?.pdpType) ?? 3,
      authMode: num(it?.pppAuthMode) ?? 0,
      username: str(it?.username),
      password: str(it?.password),
      active: truthy(it?.isEnable),
    }))
    .filter((p: ApnProfile) => p.id && (p.name || p.apn))
}

function pdpLabel(t: number): string {
  return t === 1 ? 'IPv4' : t === 2 ? 'IPv6' : 'IPv4v6'
}

function authLabel(t: number): string {
  return t === 1 ? 'PAP' : t === 2 ? 'CHAP' : tGlobal('net.apnNoAuth')
}

function ApnSection() {
  const { t } = useI18n()
  const { data, error, loading, refresh } = useAsync(() =>
    fetchAll({
      mode: () => api.get('/api/router/apn/mode'),
      profiles: () => api.get('/api/router/apn/profiles'),
      auto: () => api.get('/api/router/apn/auto-profiles'),
    }),
  )
  const [modeBusy, setModeBusy] = useState(false)
  const [actBusy, setActBusy] = useState<string | null>(null)
  const [modalOpen, setModalOpen] = useState(false)
  const [editing, setEditing] = useState<ApnProfile | null>(null)
  const [form, setForm] = useState<ApnProfile>(EMPTY_PROFILE)
  const [saving, setSaving] = useState(false)
  const [delTarget, setDelTarget] = useState<ApnProfile | null>(null)
  const [delBusy, setDelBusy] = useState(false)

  const manual = str(data?.mode?.apn_mode) === '1'
  const profiles = useMemo(() => parseProfiles(data?.profiles), [data])
  const autoProfiles = useMemo(() => parseProfiles(data?.auto), [data])
  const activeAuto = autoProfiles.find((p) => p.active) ?? autoProfiles[0] ?? null

  const setMode = async (m: boolean) => {
    setModeBusy(true)
    try {
      await api.put('/api/router/apn/mode', { apn_mode: m ? 1 : 0 })
      toast.success(m ? t('net.apnModeManualToast') : t('net.apnModeAutoToast'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
      await refresh()
    } finally {
      setModeBusy(false)
    }
  }

  const openAdd = () => {
    setEditing(null)
    setForm(EMPTY_PROFILE)
    setModalOpen(true)
  }

  const openEdit = (p: ApnProfile) => {
    setEditing(p)
    setForm({ ...p })
    setModalOpen(true)
  }

  const fillFromAuto = (id: string) => {
    const p = autoProfiles.find((x) => x.id === id)
    if (!p) return
    setForm((f) => ({ ...f, name: p.name || f.name, apn: p.apn, pdpType: p.pdpType }))
  }

  const save = async () => {
    if (!form.name.trim() || !form.apn.trim()) {
      toast.error(t('net.apnNameRequired'))
      return
    }
    setSaving(true)
    try {
      const body = {
        profilename: form.name.trim(),
        wanapn: form.apn.trim(),
        pdpType: form.pdpType,
        pppAuthMode: form.authMode,
        username: form.username,
        password: form.password,
      }
      if (editing) {
        await api.put('/api/router/apn/profiles', { profileId: editing.id, ...body })
        toast.success(t('net.apnUpdated'))
      } else {
        await api.post('/api/router/apn/profiles', body)
        toast.success(t('net.apnAdded'))
      }
      setModalOpen(false)
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setSaving(false)
    }
  }

  const activate = async (p: ApnProfile) => {
    setActBusy(p.id)
    try {
      await api.post('/api/router/apn/profiles/activate', { profileId: p.id })
      toast.success(t('net.apnActivated', { name: p.name || p.apn }))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setActBusy(null)
    }
  }

  const doDelete = async () => {
    if (!delTarget) return
    setDelBusy(true)
    try {
      await api.post('/api/router/apn/profiles/delete', { profileId: delTarget.id })
      toast.success(t('net.apnDeleted'))
      setDelTarget(null)
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setDelBusy(false)
    }
  }

  if (loading && !data) return <Spinner />
  if (error && !data) return <ErrorBox error={error} onRetry={refresh} />

  return (
    <div className="space-y-3">
      <Card title={t('net.apnModeTitle')} icon={<ListPlus size={15} />}>
        <Field label={t('net.apnManualToggle')} inline>
          <Toggle checked={manual} loading={modeBusy} onChange={setMode} />
        </Field>
        {!manual && (
          <dl className="mt-1 divide-y divide-slate-100 dark:divide-white/5">
            <KV k={t('net.apnCurMode')} v={<Badge tone="green">{t('common.auto')}</Badge>} />
            <KV
              k={t('net.apnCurApn')}
              v={activeAuto ? `${activeAuto.name || activeAuto.apn} (${activeAuto.apn})` : '--'}
            />
          </dl>
        )}
        {manual && (
          <p className="mt-1 text-xs text-slate-400">
            {t('net.apnManualHint')}
          </p>
        )}
      </Card>

      <Card
        title={t('net.apnListTitle')}
        icon={<ListPlus size={15} />}
        extra={
          <Button size="sm" icon={<Plus size={13} />} onClick={openAdd}>
            {t('net.apnNew')}
          </Button>
        }
      >
        {profiles.length === 0 ? (
          <EmptyState text={t('net.apnEmpty')} />
        ) : (
          <div className="grid gap-3 sm:grid-cols-2">
            {profiles.map((p) => (
              <div
                key={p.id}
                className="rounded-xl border border-slate-200/70 p-3 dark:border-white/5"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate text-sm font-semibold text-slate-800 dark:text-slate-100">
                    {p.name || p.apn}
                  </span>
                  {p.active ? <Badge tone="green">{t('net.apnInUse')}</Badge> : <Badge>{p.id}</Badge>}
                </div>
                <div className="mt-1 truncate text-sm text-slate-500 dark:text-slate-400">
                  APN: <span className="font-mono text-[13px]">{p.apn}</span>
                </div>
                <div className="mt-2 flex gap-1.5">
                  <Badge tone="blue">{pdpLabel(p.pdpType)}</Badge>
                  <Badge tone="purple">{authLabel(p.authMode)}</Badge>
                </div>
                <div className="mt-3 flex gap-2">
                  {!p.active && (
                    <Button size="sm" loading={actBusy === p.id} onClick={() => activate(p)}>
                      {t('net.apnActivate')}
                    </Button>
                  )}
                  <Button size="sm" variant="secondary" icon={<Pencil size={12} />} onClick={() => openEdit(p)}>
                    {t('common.edit')}
                  </Button>
                  {!p.active && (
                    <Button
                      size="sm"
                      variant="danger"
                      icon={<Trash2 size={12} />}
                      onClick={() => setDelTarget(p)}
                    >
                      {t('common.delete')}
                    </Button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </Card>

      <Modal
        open={modalOpen}
        onClose={() => setModalOpen(false)}
        title={editing ? t('net.apnEditTitle', { id: editing.id }) : t('net.apnNew')}
        footer={
          <>
            <Button variant="secondary" onClick={() => setModalOpen(false)}>
              {t('common.cancel')}
            </Button>
            <Button loading={saving} onClick={save}>
              {t('common.save')}
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          {!editing && autoProfiles.length > 0 && (
            <Field label={t('net.apnFillAuto')} hint={t('net.apnFillAutoHint')}>
              <Select value="" onChange={(e) => fillFromAuto(e.target.value)}>
                <option value="">{t('net.apnSelectAuto')}</option>
                {autoProfiles.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name || p.apn} ({p.apn})
                  </option>
                ))}
              </Select>
            </Field>
          )}
          <Field label={t('net.apnName')}>
            <Input
              value={form.name}
              onChange={(e) => setForm({ ...form, name: e.target.value })}
              placeholder={t('net.apnNamePh')}
            />
          </Field>
          <Field label="APN">
            <Input
              value={form.apn}
              onChange={(e) => setForm({ ...form, apn: e.target.value })}
              placeholder={t('net.apnValuePh')}
              className="font-mono"
            />
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label={t('net.apnPdpType')}>
              <Select
                value={form.pdpType}
                onChange={(e) => setForm({ ...form, pdpType: Number(e.target.value) })}
              >
                <option value={1}>IPv4</option>
                <option value={2}>IPv6</option>
                <option value={3}>IPv4v6</option>
              </Select>
            </Field>
            <Field label={t('net.apnAuthType')}>
              <Select
                value={form.authMode}
                onChange={(e) => setForm({ ...form, authMode: Number(e.target.value) })}
              >
                <option value={0}>{t('net.apnNoAuth')}</option>
                <option value={1}>PAP</option>
                <option value={2}>CHAP</option>
              </Select>
            </Field>
          </div>
          {form.authMode !== 0 && (
            <div className="grid grid-cols-2 gap-3">
              <Field label={t('net.username')}>
                <Input
                  value={form.username}
                  onChange={(e) => setForm({ ...form, username: e.target.value })}
                />
              </Field>
              <Field label={t('net.password')}>
                <Input
                  type="password"
                  value={form.password}
                  onChange={(e) => setForm({ ...form, password: e.target.value })}
                />
              </Field>
            </div>
          )}
        </div>
      </Modal>

      <ConfirmModal
        open={delTarget != null}
        onClose={() => setDelTarget(null)}
        onConfirm={doDelete}
        loading={delBusy}
        title={t('net.apnDelTitle')}
        danger
        confirmText={t('common.delete')}
        message={t('net.apnDelMsg', { name: delTarget?.name || delTarget?.apn || '', apn: delTarget?.apn || '' })}
      />
    </div>
  )
}

/* ---------- 页面 ---------- */

export default function Network() {
  const { t } = useI18n()
  const [tab, setTab] = useState('data')
  return (
    <div className="space-y-4">
      <PageHeader title={t('net.title')} desc={t('net.desc')} />
      <Tabs
        active={tab}
        onChange={setTab}
        tabs={[
          { key: 'data', label: t('net.tabData'), icon: <SignalIcon size={14} /> },
          { key: 'mode', label: t('net.tabMode'), icon: <NetworkIcon size={14} /> },
          { key: 'operator', label: t('net.tabOperator'), icon: <Globe size={14} /> },
          { key: 'apn', label: t('net.tabApn'), icon: <ListPlus size={14} /> },
        ]}
      />
      {tab === 'data' && <DataConnection />}
      {tab === 'mode' && <NetworkModeSection />}
      {tab === 'operator' && <OperatorSection />}
      {tab === 'apn' && <ApnSection />}
    </div>
  )
}
