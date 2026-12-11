import { useEffect, useState } from 'react'
import {
  Cpu,
  Power,
  BatteryCharging,
  Usb,
  RotateCcw,
  Eraser,
  Zap,
  Rocket,
  AlertTriangle,
  Download,
  RefreshCw,
} from 'lucide-react'
import { api } from '../lib/api'
import { useAsync, usePoll } from '../lib/hooks'
import { fmtBytes, fmtUptime, num, num0 } from '../lib/format'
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
  Progress,
  Stat,
  Spinner,
  ErrorBox,
  PageHeader,
  toast,
} from '../components/ui'

export default function DevicePage() {
  const { t, lang } = useI18n()
  const usbModes = [
    { value: 'charge', label: t('dev.usbCharge') },
    { value: 'rndis', label: t('dev.usbRndis') },
    { value: 'debug', label: t('dev.usbDebug') },
  ] as const

  const system = useAsync(() => api.get('/api/device/system'), [])
  const device = useAsync(() => api.get('/api/device'), [])
  const charge = useAsync(() => api.get('/api/device/charge-control'), [])
  const fastboot = useAsync(() => api.get('/api/device/fast-boot'), [])
  const powersave = useAsync(() => api.post('/api/device/power-save', { deviceInfoList: ['power_saver_mode'] }), [])
  const charger = useAsync(() => api.get('/api/device/charger'), [])
  const usb = useAsync(() => api.get('/api/usb/status'), [])

  /* ---- 软件更新 (Fork OTA) ---- */
  const upd = useAsync(() => api.get('/api/update/status'), [])
  const [updBusy, setUpdBusy] = useState(false)
  const [updConfirm, setUpdConfirm] = useState(false)
  const [updApplying, setUpdApplying] = useState(false)

  const u = upd.data
  const uActive = u?.state === 'downloading' || u?.state === 'installing' || u?.state === 'restarting'
  usePoll(
    async () => {
      try {
        const res = await api.get('/api/update/status')
        upd.setData(res)
      } catch {
        /* ignore while restarting */
      }
    },
    2000,
    uActive,
  )

  const checkUpdates = async () => {
    setUpdBusy(true)
    try {
      const res = await api.post('/api/update/check')
      upd.setData(res)
      if (res?.error) toast.error(t('upd.checkFail', { err: res.error }))
      else if (res?.latest?.available) toast.success(t('upd.available', { ver: res.latest.version }))
      else toast.info(t('upd.upToDate'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setUpdBusy(false)
    }
  }

  const applyUpdate = async () => {
    setUpdApplying(true)
    try {
      const res = await api.post('/api/update/apply')
      upd.setData(res)
      setUpdConfirm(false)
      toast.info(t('upd.stateDownloading'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setUpdApplying(false)
    }
  }

  /* ---- 重启 / 恢复出厂 ---- */
  const [rebootOpen, setRebootOpen] = useState(false)
  const [rebootBusy, setRebootBusy] = useState(false)
  const doReboot = async () => {
    setRebootBusy(true)
    try {
      await api.post('/api/device/reboot')
      toast.success(t('dev.rebootToast'))
      setRebootOpen(false)
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setRebootBusy(false)
    }
  }

  const [resetOpen, setResetOpen] = useState(false)
  const [resetText, setResetText] = useState('')
  const [resetBusy, setResetBusy] = useState(false)
  const doFactoryReset = async () => {
    if (resetText !== 'RESET') return
    setResetBusy(true)
    try {
      await api.post('/api/device/factory-reset')
      toast.success(t('dev.resetToast'))
      setResetOpen(false)
      setResetText('')
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setResetBusy(false)
    }
  }

  /* ---- 省电模式 / 快速启动 ---- */
  const [psBusy, setPsBusy] = useState(false)
  const psOn = String(powersave.data?.power_saver_mode ?? '') === '1'
  const togglePowerSave = async (v: boolean) => {
    setPsBusy(true)
    try {
      await api.put('/api/device/power-save', { deviceInfoList: { power_saver_mode: v ? '1' : '0' } })
      if (powersave.data) powersave.setData({ ...powersave.data, power_saver_mode: v ? '1' : '0' })
      toast.success(v ? t('dev.psOn') : t('dev.psOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setPsBusy(false)
    }
  }

  const [fbBusy, setFbBusy] = useState(false)
  const fbOn = String(fastboot.data?.fast_boot ?? '') === '1'
  const toggleFastBoot = async (v: boolean) => {
    setFbBusy(true)
    try {
      const r = await api.put('/api/device/fast-boot', { fast_boot: v ? '1' : '0' })
      fastboot.setData(r)
      toast.success(v ? t('dev.fbOn') : t('dev.fbOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setFbBusy(false)
    }
  }

  /* ---- 充电管理 ---- */
  const [stopBusy, setStopBusy] = useState(false)
  const toggleStop = async (v: boolean) => {
    setStopBusy(true)
    try {
      const r = await api.put('/api/device/charge-control', { charging_stopped: v })
      charge.setData(r)
      toast.success(v ? t('dev.stopChargeOn') : t('dev.stopChargeOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setStopBusy(false)
    }
  }

  const [clEnabled, setClEnabled] = useState(false)
  const [clLimit, setClLimit] = useState('80')
  const [clHyst, setClHyst] = useState('5')
  const [clBusy, setClBusy] = useState(false)

  useEffect(() => {
    const c = charge.data
    if (c) {
      setClEnabled(c.charge_limit_enabled === true)
      setClLimit(String(c.charge_limit ?? 80))
      setClHyst(String(c.hysteresis ?? 5))
    }
  }, [charge.data])

  const saveChargeLimit = async () => {
    setClBusy(true)
    try {
      const r = await api.put('/api/device/charge-control', {
        charge_limit_enabled: clEnabled,
        charge_limit: num0(clLimit),
        hysteresis: num0(clHyst),
      })
      charge.setData(r)
      toast.success(clEnabled ? t('dev.clSaved', { n: clLimit }) : t('dev.clOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setClBusy(false)
    }
  }

  /* ---- USB ---- */
  const [usbMode, setUsbMode] = useState('')
  const [usbBusy, setUsbBusy] = useState(false)
  const [adbOpen, setAdbOpen] = useState(false)

  useEffect(() => {
    if (usb.data?.mode) setUsbMode(String(usb.data.mode))
  }, [usb.data])

  const switchUsbMode = async (mode: string) => {
    setUsbBusy(true)
    try {
      await api.put('/api/usb/mode', { mode })
      toast.success(t('dev.usbSwitched', { mode: usbModes.find((m) => m.value === mode)?.label ?? mode }))
      usb.refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setUsbBusy(false)
      setAdbOpen(false)
    }
  }

  const applyUsbMode = () => {
    if (!usbMode || usbMode === String(usb.data?.mode ?? '')) return
    if (usbMode === 'debug') {
      setAdbOpen(true)
    } else {
      switchUsbMode(usbMode)
    }
  }

  const [pbBusy, setPbBusy] = useState(false)
  const [pbOpen, setPbOpen] = useState(false)
  const pbOn = num(charger.data?.otg_powerbank_state) === 1
  const setPowerbank = async (v: boolean) => {
    setPbBusy(true)
    try {
      await api.put('/api/usb/powerbank', { state: v ? 1 : 0 })
      if (charger.data) charger.setData({ ...charger.data, otg_powerbank_state: v ? 1 : 0 })
      toast.success(v ? t('dev.pbOn') : t('dev.pbOff'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setPbBusy(false)
      setPbOpen(false)
    }
  }
  const togglePowerbank = (v: boolean) => {
    if (v) setPbOpen(true)
    else setPowerbank(false)
  }

  /* ---- 系统信息派生 ---- */
  const sys = system.data
  const release = sys?.release
  const firmware = release?.description || [release?.distribution, release?.version].filter(Boolean).join(' ') || '--'
  const memTotal = num0(sys?.total) * 1024
  const memFree = num0(sys?.free) * 1024
  const capacity = num(charge.data?.capacity)

  const latestNotes = (() => {
    const n = u?.latest?.notes
    if (!n) return ''
    if (typeof n === 'string') return n
    return n[lang] ?? n['en-US'] ?? n['zh-CN'] ?? Object.values(n)[0] ?? ''
  })()

  return (
    <div className="space-y-4">
      <PageHeader title={t('dev.title')} desc={t('dev.desc')} />

      {/* 系统信息 */}
      <Card title={t('dev.sysInfo')} icon={<Cpu size={15} />}>
        {system.loading && !system.data ? (
          <Spinner />
        ) : system.error && !system.data ? (
          <ErrorBox error={system.error} onRetry={system.refresh} />
        ) : (
          <dl className="divide-y divide-slate-100 dark:divide-white/5">
            <KV k={t('dev.model')} v={sys?.model || sys?.board_name} />
            <KV k={t('dev.firmware')} v={firmware} />
            <KV k={t('dash.kernel')} v={sys?.kernel} mono />
            <KV k={t('dash.hostname')} v={sys?.hostname || device.data?.hostname} />
            <KV k={t('dash.uptime')} v={fmtUptime(num(sys?.uptime ?? device.data?.uptime_secs))} />
            <KV
              k={t('dash.loadAvg')}
              v={
                device.data?.load_avg
                  ? (device.data.load_avg as number[]).map((l) => l.toFixed(2)).join('  ')
                  : '--'
              }
            />
            <KV
              k={t('dash.memory')}
              v={memTotal > 0 ? `${fmtBytes(memTotal - memFree)} / ${fmtBytes(memTotal)}` : '--'}
            />
          </dl>
        )}
      </Card>

      {/* OpenU60 International Fork Updates */}
      <Card
        title={t('upd.cardTitle')}
        icon={<Download size={15} />}
        extra={
          <Button
            size="sm"
            variant="secondary"
            icon={<RefreshCw size={13} />}
            loading={updBusy || u?.state === 'checking'}
            disabled={!u?.supported || uActive}
            onClick={checkUpdates}
          >
            {updBusy ? t('upd.checking') : t('upd.checkBtn')}
          </Button>
        }
      >
        {u ? (
          <div className="space-y-3">
            <dl className="divide-y divide-slate-100 dark:divide-white/5">
              <KV
                k={t('upd.channel')}
                v={<Badge tone="brand">{t('upd.channelIntl', { repo: u.fork_repo || 'Pietr/openu60' })}</Badge>}
              />
              <KV k={t('upd.currentVer')} v={`${u.version || '--'} (build ${u.build ?? '--'})`} mono />
            </dl>
            {!u.supported && <p className="text-xs text-slate-400">{t('upd.unsupported')}</p>}
            {uActive && (
              <div className="space-y-2 rounded-xl bg-brand-500/10 p-3">
                <div className="text-xs font-medium text-brand-500">
                  {u.state === 'downloading'
                    ? t('upd.stateDownloading')
                    : u.state === 'installing'
                      ? t('upd.stateInstalling')
                      : t('upd.stateRestarting')}
                </div>
                {u.total > 0 && <Progress value={(u.done / u.total) * 100} />}
              </div>
            )}
            {u.error && <p className="text-xs text-red-500">{u.error}</p>}
            {u.latest && (
              <div className="rounded-xl border border-slate-200/70 p-3 dark:border-white/10">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="text-sm font-semibold text-slate-800 dark:text-white">
                    {u.latest.available
                      ? t('upd.available', { ver: u.latest.version })
                      : t('upd.upToDate')}
                  </div>
                  {u.latest.size > 0 && (
                    <Badge tone="slate">{fmtBytes(u.latest.size)}</Badge>
                  )}
                </div>
                {u.latest.upstream_version && (
                  <p className="mt-1 text-xs text-slate-400">
                    {t('upd.upstreamBase')}: {u.latest.upstream_version}
                    {u.latest.upstream_sha ? ` (${String(u.latest.upstream_sha).slice(0, 7)})` : ''}
                  </p>
                )}
                {latestNotes && (
                  <div className="mt-2 rounded-lg bg-slate-50 p-2.5 text-xs whitespace-pre-wrap text-slate-600 dark:bg-white/5 dark:text-slate-300">
                    {latestNotes}
                  </div>
                )}
                {u.latest.available && !uActive && (
                  <div className="mt-3">
                    <Button size="sm" icon={<Download size={13} />} onClick={() => setUpdConfirm(true)}>
                      {t('upd.installBtn')}
                    </Button>
                  </div>
                )}
              </div>
            )}
            {u.last_result && (
              <p className={`text-xs ${u.last_result.ok ? 'text-emerald-500' : 'text-red-500'}`}>
                {u.last_result.ok
                  ? t('upd.lastOk', { build: u.last_result.build })
                  : t('upd.lastFail', { build: u.last_result.build, msg: u.last_result.message })}
              </p>
            )}
            <p className="text-[11px] text-slate-400">{t('upd.disclaimer')}</p>
          </div>
        ) : (
          <Spinner />
        )}
      </Card>

      <div className="grid gap-3 lg:grid-cols-2">
        {/* 电源 */}
        <Card title={t('dev.powerCard')} icon={<Power size={15} />}>
          <div className="divide-y divide-slate-100 dark:divide-white/5">
            <div className="flex items-center justify-between gap-3 py-2.5">
              <div>
                <div className="text-sm text-slate-700 dark:text-slate-200">{t('dev.rebootTitle')}</div>
                <div className="text-xs text-slate-400">{t('dev.rebootSub')}</div>
              </div>
              <Button size="sm" variant="danger" icon={<RotateCcw size={13} />} onClick={() => setRebootOpen(true)}>
                {t('common.restart')}
              </Button>
            </div>
            <div className="flex items-center justify-between gap-3 py-2.5">
              <div>
                <div className="text-sm text-slate-700 dark:text-slate-200">{t('dev.resetTitle')}</div>
                <div className="text-xs text-slate-400">{t('dev.resetSub')}</div>
              </div>
              <Button size="sm" variant="danger" icon={<Eraser size={13} />} onClick={() => setResetOpen(true)}>
                {t('dev.resetBtn')}
              </Button>
            </div>
            <div className="flex items-center justify-between gap-3 py-2.5">
              <div>
                <div className="flex items-center gap-1.5 text-sm text-slate-700 dark:text-slate-200">
                  <Zap size={13} className="text-brand-500" />
                  {t('dev.powerSave')}
                </div>
                <div className="text-xs text-slate-400">{t('dev.powerSaveSub')}</div>
              </div>
              <Toggle checked={psOn} loading={psBusy} disabled={!powersave.data} onChange={togglePowerSave} />
            </div>
            <div className="flex items-center justify-between gap-3 py-2.5">
              <div>
                <div className="flex items-center gap-1.5 text-sm text-slate-700 dark:text-slate-200">
                  <Rocket size={13} className="text-brand-500" />
                  {t('dev.fastBoot')}
                </div>
                <div className="text-xs text-slate-400">{t('dev.fastBootSub')}</div>
              </div>
              <Toggle checked={fbOn} loading={fbBusy} disabled={!fastboot.data} onChange={toggleFastBoot} />
            </div>
          </div>
        </Card>

        {/* 充电管理 */}
        <Card title={t('dev.chargeCard')} icon={<BatteryCharging size={15} />}>
          {charge.loading && !charge.data ? (
            <Spinner />
          ) : charge.error && !charge.data ? (
            <ErrorBox error={charge.error} onRetry={charge.refresh} />
          ) : (
            <div className="space-y-3">
              <div className="grid grid-cols-2 gap-3">
                <Stat label={t('dev.batLevel')} value={capacity != null ? `${capacity}%` : '--'} />
                <Stat label={t('dev.batState')} value={charge.data?.battery_status || '--'} />
              </div>
              <Progress value={capacity ?? 0} tone="auto" />

              <div className="flex items-center justify-between gap-3 border-t border-slate-100 pt-3 dark:border-white/5">
                <div>
                  <div className="text-sm text-slate-700 dark:text-slate-200">{t('dev.bypassTitle')}</div>
                  <div className="text-xs text-slate-400">{t('dev.bypassSub')}</div>
                </div>
                <Toggle checked={charge.data?.charging_stopped === true} loading={stopBusy} onChange={toggleStop} />
              </div>

              <div className="space-y-2 border-t border-slate-100 pt-3 dark:border-white/5">
                <div className="flex items-center justify-between gap-3">
                  <div>
                    <div className="text-sm text-slate-700 dark:text-slate-200">{t('dev.clTitle')}</div>
                    <div className="text-xs text-slate-400">{t('dev.clSub')}</div>
                  </div>
                  <Toggle checked={clEnabled} onChange={setClEnabled} />
                </div>
                {clEnabled && (
                  <div className="grid grid-cols-2 gap-3">
                    <Field label={t('dev.clLimit')}>
                      <Select value={clLimit} onChange={(e) => setClLimit(e.target.value)}>
                        {[60, 65, 70, 75, 80, 85, 90, 95, 100].map((v) => (
                          <option key={v} value={String(v)}>
                            {v}%
                          </option>
                        ))}
                      </Select>
                    </Field>
                    <Field label={t('dev.clHyst')} hint={t('dev.clHystHint')}>
                      <Input value={clHyst} onChange={(e) => setClHyst(e.target.value)} inputMode="numeric" />
                    </Field>
                  </div>
                )}
                <div className="flex justify-end">
                  <Button size="sm" variant="secondary" loading={clBusy} onClick={saveChargeLimit}>
                    {t('dev.saveCharge')}
                  </Button>
                </div>
              </div>
            </div>
          )}
        </Card>
      </div>

      {/* USB */}
      <Card title={t('dev.usbCard')} icon={<Usb size={15} />}>
        {usb.loading && !usb.data ? (
          <Spinner />
        ) : usb.error && !usb.data ? (
          <ErrorBox error={usb.error} onRetry={usb.refresh} />
        ) : (
          <div className="space-y-3">
            <dl className="divide-y divide-slate-100 dark:divide-white/5">
              <KV
                k={t('net.apnCurMode')}
                v={
                  <Badge tone="brand">
                    {usbModes.find((m) => m.value === String(usb.data?.mode ?? ''))?.label ??
                      (usb.data?.mode || '--')}
                  </Badge>
                }
              />
              <KV
                k={t('dev.usbCable')}
                v={
                  String(usb.data?.typec_cc ?? 'no_cc') !== 'no_cc' ? (
                    <Badge tone="green">{t('net.connected')}</Badge>
                  ) : (
                    <Badge tone="slate">{t('net.disconnected')}</Badge>
                  )
                }
              />
              <KV
                k={t('dev.usbDataLink')}
                v={num(usb.data?.connect) === 1 ? <Badge tone="green">{t('dev.usbEstablished')}</Badge> : <Badge tone="slate">{t('dev.usbNotEstablished')}</Badge>}
              />
            </dl>

            <div className="flex items-end gap-2 border-t border-slate-100 pt-3 dark:border-white/5">
              <div className="flex-1">
                <Field label={t('dev.usbMode')} hint={t('dev.usbHint')}>
                  <Select value={usbMode} onChange={(e) => setUsbMode(e.target.value)}>
                    {usbModes.map((m) => (
                      <option key={m.value} value={m.value}>
                        {m.label}
                      </option>
                    ))}
                  </Select>
                </Field>
              </div>
              <Button
                size="sm"
                loading={usbBusy}
                disabled={!usbMode || usbMode === String(usb.data?.mode ?? '')}
                onClick={applyUsbMode}
              >
                {t('dev.switchBtn')}
              </Button>
            </div>

            <div className="flex items-center justify-between gap-3 border-t border-slate-100 pt-3 dark:border-white/5">
              <div>
                <div className="text-sm text-slate-700 dark:text-slate-200">{t('dev.pbTitle')}</div>
                <div className="text-xs text-slate-400">{t('dev.pbSub')}</div>
              </div>
              <Toggle checked={pbOn} loading={pbBusy} disabled={!charger.data} onChange={togglePowerbank} />
            </div>
          </div>
        )}
      </Card>

      {/* Fork Update confirmation */}
      <ConfirmModal
        open={updConfirm}
        onClose={() => setUpdConfirm(false)}
        onConfirm={applyUpdate}
        title={t('upd.confirmTitle', { ver: u?.latest?.version ?? '' })}
        message={t('upd.confirmMsg', { repo: u?.fork_repo || 'Pietr/openu60' })}
        loading={updApplying}
        confirmText={t('upd.installBtn')}
      />

      {/* 重启确认 */}
      <ConfirmModal
        open={rebootOpen}
        onClose={() => setRebootOpen(false)}
        onConfirm={doReboot}
        title={t('dev.rebootTitle')}
        message={t('dev.rebootConfirmMsg')}
        danger
        loading={rebootBusy}
        confirmText={t('common.restart')}
      />

      {/* 恢复出厂确认（输入 RESET） */}
      <Modal
        open={resetOpen}
        onClose={() => setResetOpen(false)}
        title={t('dev.resetTitle')}
        footer={
          <>
            <Button variant="secondary" onClick={() => setResetOpen(false)}>
              {t('common.cancel')}
            </Button>
            <Button variant="danger" loading={resetBusy} disabled={resetText !== 'RESET'} onClick={doFactoryReset}>
              {t('dev.resetBtn')}
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <div className="flex items-start gap-3 text-sm text-slate-600 dark:text-slate-300">
            <AlertTriangle size={18} className="mt-0.5 shrink-0 text-red-500" />
            <p>{t('dev.resetConfirmWarn')}</p>
          </div>
          <Input
            value={resetText}
            onChange={(e) => setResetText(e.target.value)}
            placeholder={t('dev.resetPh')}
            className="font-mono"
            autoFocus
          />
        </div>
      </Modal>

      {/* ADB 确认 */}
      <ConfirmModal
        open={adbOpen}
        onClose={() => setAdbOpen(false)}
        onConfirm={() => switchUsbMode('debug')}
        title={t('dev.adbTitle')}
        message={t('dev.adbMsg')}
        loading={usbBusy}
        confirmText={t('common.confirm')}
      />

      {/* 充电宝确认 */}
      <ConfirmModal
        open={pbOpen}
        onClose={() => setPbOpen(false)}
        onConfirm={() => setPowerbank(true)}
        title={t('dev.pbTitleModal')}
        message={t('dev.pbMsg')}
        loading={pbBusy}
        confirmText={t('common.enable')}
      />
    </div>
  )
}
