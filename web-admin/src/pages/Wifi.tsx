import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { Wifi as WifiIcon, Users, Eye, EyeOff, RefreshCw, Save, ShieldCheck } from 'lucide-react'
import { api, fetchAll } from '../lib/api'
import { useAsync } from '../lib/hooks'
import { num, fmtUptime } from '../lib/format'
import { useI18n, tGlobal } from '../i18n'
import {
  PageHeader,
  Card,
  Badge,
  Button,
  Field,
  Input,
  Select,
  Toggle,
  Spinner,
  ErrorBox,
  toast,
} from '../components/ui'

/* ---------- 工具 ---------- */

function str(v: unknown): string {
  return v == null ? '' : String(v)
}

function asBool(v: unknown): boolean {
  if (typeof v === 'string') return v === '1' || v.toLowerCase() === 'true' || v.toLowerCase() === 'on'
  if (typeof v === 'number') return v !== 0
  return v === true
}

interface Opt {
  value: string
  label: string
}

function withCurrent(options: Opt[], current: string): Opt[] {
  if (current && !options.some((o) => o.value === current)) {
    return [...options, { value: current, label: tGlobal('net.currentVal', { val: current }) }]
  }
  return options
}

function normChannel(v: unknown): string {
  const s = str(v)
  return s === '' || s === '0' ? 'auto' : s
}

function encOptions(t: (k: string, v?: any) => string): Opt[] {
  return [
    { value: 'none', label: t('wifi.encNone') },
    { value: 'psk+tkip', label: 'WPA-PSK / TKIP' },
    { value: 'psk+ccmp', label: 'WPA-PSK / AES' },
    { value: 'psk2+ccmp', label: 'WPA2-PSK / AES' },
    { value: 'psk-mixed+ccmp', label: t('wifi.encMixedWpa') },
    { value: 'sae', label: 'WPA3-SAE' },
    { value: 'sae-mixed', label: t('wifi.encMixedWpa3') },
  ]
}

function ch2gOptions(t: (k: string, v?: any) => string): Opt[] {
  return [
    { value: 'auto', label: t('common.auto') },
    ...Array.from({ length: 13 }, (_, i) => ({ value: String(i + 1), label: t('wifi.chN', { n: i + 1 }) })),
  ]
}

function ch5gOptions(t: (k: string, v?: any) => string): Opt[] {
  return [
    { value: 'auto', label: t('common.auto') },
    ...['36', '40', '44', '48', '52', '56', '60', '64', '100', '104', '108', '112', '116', '120', '124', '128', '132', '136', '140', '149', '153', '157', '161', '165'].map(
      (v) => ({ value: v, label: t('wifi.chN', { n: v }) }),
    ),
  ]
}

function ht2gOptions(t: (k: string, v?: any) => string): Opt[] {
  return [
    { value: 'auto', label: t('common.auto') },
    { value: 'EHT20', label: '20 MHz' },
    { value: 'EHT40', label: '40 MHz' },
  ]
}

function ht5gOptions(t: (k: string, v?: any) => string): Opt[] {
  return [
    { value: 'auto', label: t('common.auto') },
    { value: 'EHT20', label: '20 MHz' },
    { value: 'EHT40', label: '40 MHz' },
    { value: 'EHT80', label: '80 MHz' },
    { value: 'EHT160', label: '160 MHz' },
  ]
}

const TX_OPTIONS: Opt[] = [
  { value: '25', label: '25%' },
  { value: '50', label: '50%' },
  { value: '75', label: '75%' },
  { value: '100', label: '100%' },
]

function guestTimeOptions(t: (k: string, v?: any) => string): Opt[] {
  return [
    { value: '0', label: t('wifi.guestUnlimited') },
    { value: '30', label: t('wifi.guestMins', { n: 30 }) },
    { value: '60', label: t('wifi.guestHour1') },
    { value: '120', label: t('wifi.guestHours', { n: 2 }) },
    { value: '240', label: t('wifi.guestHours', { n: 4 }) },
    { value: '480', label: t('wifi.guestHours', { n: 8 }) },
    { value: '720', label: t('wifi.guestHours', { n: 12 }) },
    { value: '1440', label: t('wifi.guestHours', { n: 24 }) },
  ]
}

function PasswordInput({
  value,
  onChange,
  placeholder,
}: {
  value: string
  onChange: (v: string) => void
  placeholder?: string
}) {
  const { t } = useI18n()
  const [show, setShow] = useState(false)
  return (
    <div className="relative">
      <Input
        type={show ? 'text' : 'password'}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        className="pr-9"
        autoComplete="off"
      />
      <button
        type="button"
        title={show ? t('wifi.hidePwd') : t('wifi.showPwd')}
        onClick={() => setShow(!show)}
        className="absolute right-2 top-1/2 -translate-y-1/2 rounded p-1 text-slate-400 hover:text-slate-600 dark:hover:text-slate-200"
      >
        {show ? <EyeOff size={15} /> : <Eye size={15} />}
      </button>
    </div>
  )
}

interface BandFields {
  ssid: string
  key: string
  enc: string
  hidden: boolean
  channel: string
  htmode: string
  txpower: string
}

function BandSection({
  title,
  icon,
  enabled,
  fields,
  actualChannel,
  actualBw,
  channelOptions,
  htOptions,
  radioBusy,
  saving,
  onPatch,
  onToggleRadio,
  onSave,
}: {
  title: string
  icon: ReactNode
  enabled: boolean
  fields: BandFields
  actualChannel: string
  actualBw: string
  channelOptions: Opt[]
  htOptions: Opt[]
  radioBusy: boolean
  saving: boolean
  onPatch: (p: Partial<BandFields>) => void
  onToggleRadio: (v: boolean) => void
  onSave: () => void
}) {
  const { t } = useI18n()
  const encOpts = useMemo(() => withCurrent(encOptions(t), fields.enc), [t, fields.enc])
  const chOpts = useMemo(() => withCurrent(channelOptions, fields.channel), [channelOptions, fields.channel])
  const htOpts = useMemo(() => withCurrent(htOptions, fields.htmode), [htOptions, fields.htmode])
  const txOpts = useMemo(() => withCurrent(TX_OPTIONS, fields.txpower), [fields.txpower])

  return (
    <Card
      title={title}
      icon={icon}
      extra={
        <span className="flex items-center gap-2">
          <span className="text-xs text-slate-400">{enabled ? t('common.enabled') : t('common.disabled')}</span>
          <Toggle checked={enabled} loading={radioBusy} onChange={onToggleRadio} />
        </span>
      }
    >
      <div className="space-y-3">
        <Field label="SSID">
          <Input value={fields.ssid} onChange={(e) => onPatch({ ssid: e.target.value })} maxLength={32} />
        </Field>
        <Field label={t('net.password')} hint={fields.enc === 'none' ? t('wifi.openHint') : t('wifi.wpaHint')}>
          <PasswordInput value={fields.key} onChange={(v) => onPatch({ key: v })} placeholder={t('wifi.keyPh')} />
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label={t('wifi.enc')}>
            <Select value={fields.enc} onChange={(e) => onPatch({ enc: e.target.value })}>
              {encOpts.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field
            label={t('wifi.channel')}
            hint={actualChannel ? `${t('wifi.actualCh', { ch: actualChannel })}${actualBw ? ` · ${actualBw}` : ''}` : undefined}
          >
            <Select value={fields.channel} onChange={(e) => onPatch({ channel: e.target.value })}>
              {chOpts.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={t('wifi.bw')}>
            <Select value={fields.htmode} onChange={(e) => onPatch({ htmode: e.target.value })}>
              {htOpts.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field label={t('wifi.txPower')}>
            <Select value={fields.txpower} onChange={(e) => onPatch({ txpower: e.target.value })}>
              {txOpts.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
        </div>
        <Field label={t('wifi.hiddenSsid')} inline>
          <Toggle checked={fields.hidden} onChange={(v) => onPatch({ hidden: v })} />
        </Field>
        <div className="flex items-center justify-between gap-2 border-t border-slate-100 pt-3 dark:border-white/5">
          <span className="text-xs text-slate-400">{t('wifi.reloadNote')}</span>
          <Button size="sm" icon={<Save size={13} />} loading={saving} onClick={onSave}>
            {t('common.save')}
          </Button>
        </div>
      </div>
    </Card>
  )
}

/* ---------- 主页面 ---------- */

interface GuestFields {
  enabled: boolean
  ssid: string
  key: string
  enc: string
  hidden: boolean
  isolate: boolean
  time: string
}

export default function WifiPage() {
  const { t } = useI18n()
  const { data, error, loading, refresh } = useAsync(() =>
    fetchAll({
      status: () => api.get('/api/wifi/status'),
      guest: () => api.get('/api/wifi/guest'),
    }),
  )
  const st = data?.status
  const g = data?.guest

  /* ----- 全局开关 ----- */
  const [globalBusy, setGlobalBusy] = useState<string | null>(null)
  const toggleGlobal = async (key: 'wifi_onoff' | 'wifi6_switch', v: boolean) => {
    setGlobalBusy(key)
    try {
      await api.put('/api/wifi/settings', { [key]: v ? '1' : '0' })
      toast.success(v ? t('common.on') : t('common.off'))
      if (key === 'wifi_onoff' && !v) toast.info(t('wifi.wifiOffInfo'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setGlobalBusy(null)
    }
  }

  /* ----- 频段表单 ----- */
  const [f2, setF2] = useState<BandFields | null>(null)
  const [f5, setF5] = useState<BandFields | null>(null)
  useEffect(() => {
    if (!st) return
    setF2((prev) =>
      prev ?? {
        ssid: str(st.ssid_2g),
        key: str(st.key_2g),
        enc: str(st.encryption_2g),
        hidden: asBool(st.hidden_2g),
        channel: normChannel(st.channel_2g),
        htmode: str(st.htmode_2g),
        txpower: str(st.txpower_2g) || '100',
      },
    )
    setF5((prev) =>
      prev ?? {
        ssid: str(st.ssid_5g),
        key: str(st.key_5g),
        enc: str(st.encryption_5g),
        hidden: asBool(st.hidden_5g),
        channel: normChannel(st.channel_5g),
        htmode: str(st.htmode_5g),
        txpower: str(st.txpower_5g) || '100',
      },
    )
  }, [st])

  const [radioBusy, setRadioBusy] = useState<string | null>(null)
  const toggleRadio = async (band: '2g' | '5g', enabled: boolean) => {
    setRadioBusy(band)
    try {
      await api.put('/api/wifi/settings', {
        [band === '2g' ? 'radio2_disabled' : 'radio5_disabled']: enabled ? '0' : '1',
      })
      toast.success(enabled ? t('wifi.bandOn') : t('wifi.bandOff'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setRadioBusy(null)
    }
  }

  const [bandSaving, setBandSaving] = useState<string | null>(null)
  const saveBand = async (band: '2g' | '5g') => {
    const f = band === '2g' ? f2 : f5
    if (!f) return
    setBandSaving(band)
    const p = band === '2g' ? '2g' : '5g'
    try {
      await api.put('/api/wifi/settings', {
        [`ssid_${p}`]: f.ssid,
        [`key_${p}`]: f.key,
        [`encryption_${p}`]: f.enc,
        [`hidden_${p}`]: f.hidden ? '1' : '0',
        [`channel_${p}`]: f.channel,
        [`htmode_${p}`]: f.htmode,
        [`txpower_${p}`]: f.txpower,
      })
      toast.success(t('wifi.savedReload'))
      toast.info(t('wifi.reconnectSoon'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBandSaving(null)
    }
  }

  /* ----- 访客网络 ----- */
  const [gf, setGf] = useState<GuestFields | null>(null)
  useEffect(() => {
    if (!g) return
    setGf((prev) =>
      prev ?? {
        enabled: str(g.disabled_2g) !== '1',
        ssid: str(g.ssid),
        key: str(g.key),
        enc: str(g.encryption),
        hidden: asBool(g.hidden),
        isolate: asBool(g.isolate),
        time: str(g.guest_active_time) || '0',
      },
    )
  }, [g])

  const [guestBusy, setGuestBusy] = useState(false)
  const [guestSaving, setGuestSaving] = useState(false)
  const saveGuest = async (patch: Partial<Record<string, string>>, silent = false) => {
    await api.put('/api/wifi/guest', patch)
    if (!silent) {
      toast.success(t('wifi.guestSaved'))
      toast.info(t('wifi.reconnectSoon'))
    }
  }
  const toggleGuest = async (enabled: boolean) => {
    setGuestBusy(true)
    try {
      await saveGuest({ guest_disabled: enabled ? '0' : '1' }, true)
      toast.success(enabled ? t('wifi.guestOn') : t('wifi.guestOff'))
      setGf((prev) => (prev ? { ...prev, enabled } : prev))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setGuestBusy(false)
    }
  }
  const submitGuest = async () => {
    if (!gf) return
    setGuestSaving(true)
    try {
      await saveGuest({
        guest_ssid: gf.ssid,
        guest_key: gf.key,
        guest_encryption: gf.enc,
        guest_hidden: gf.hidden ? '1' : '0',
        guest_isolate: gf.isolate ? '1' : '0',
        guest_active_time: gf.time,
      })
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setGuestSaving(false)
    }
  }

  if (loading) return <Spinner />
  if (error) return <ErrorBox error={error} onRetry={refresh} />

  const remaining = num(g?.remaining_seconds)

  return (
    <div className="space-y-4">
      <PageHeader
        title={t('wifi.title')}
        desc={t('wifi.desc')}
        extra={
          <Button size="sm" variant="secondary" icon={<RefreshCw size={13} />} onClick={refresh}>
            {t('common.refresh')}
          </Button>
        }
      />

      {/* 全局开关 */}
      <Card title={t('wifi.overview')} icon={<WifiIcon size={15} />}>
        <div className="flex flex-wrap items-center gap-x-8 gap-y-3">
          <Field label={t('wifi.masterSwitch')} inline>
            <Toggle
              checked={asBool(st?.wifi_onoff)}
              loading={globalBusy === 'wifi_onoff'}
              onChange={(v) => toggleGlobal('wifi_onoff', v)}
            />
          </Field>
          <Field label={t('wifi.mloSwitch')} inline>
            <Toggle
              checked={asBool(st?.wifi6_switch)}
              loading={globalBusy === 'wifi6_switch'}
              onChange={(v) => toggleGlobal('wifi6_switch', v)}
            />
          </Field>
          <span className="flex items-center gap-2 text-sm text-slate-500 dark:text-slate-400">
            <Users size={14} />
            2.4G <Badge tone="brand">{st?.clients_2g ?? '--'}</Badge>
            5G <Badge tone="brand">{st?.clients_5g ?? '--'}</Badge>
            {t('wifi.clientsTotal')} <Badge tone="green">{st?.clients_total ?? '--'}</Badge>
          </span>
        </div>
      </Card>

      {/* 双频设置 */}
      <div className="grid items-start gap-3 lg:grid-cols-2">
        {f2 && (
          <BandSection
            title={t('wifi.band24')}
            icon={<Badge tone="blue">2.4G</Badge>}
            enabled={!asBool(st?.radio2_disabled)}
            fields={f2}
            actualChannel={str(st?.actual_channel_2g)}
            actualBw={str(st?.actual_bw_2g)}
            channelOptions={ch2gOptions(t)}
            htOptions={ht2gOptions(t)}
            radioBusy={radioBusy === '2g'}
            saving={bandSaving === '2g'}
            onPatch={(p) => setF2({ ...f2, ...p })}
            onToggleRadio={(v) => toggleRadio('2g', v)}
            onSave={() => saveBand('2g')}
          />
        )}
        {f5 && (
          <BandSection
            title={t('wifi.band5')}
            icon={<Badge tone="purple">5G</Badge>}
            enabled={!asBool(st?.radio5_disabled)}
            fields={f5}
            actualChannel={str(st?.actual_channel_5g)}
            actualBw={str(st?.actual_bw_5g)}
            channelOptions={ch5gOptions(t)}
            htOptions={ht5gOptions(t)}
            radioBusy={radioBusy === '5g'}
            saving={bandSaving === '5g'}
            onPatch={(p) => setF5({ ...f5, ...p })}
            onToggleRadio={(v) => toggleRadio('5g', v)}
            onSave={() => saveBand('5g')}
          />
        )}
      </div>

      {/* 访客网络 */}
      {gf && (
        <Card
          title={t('wifi.guestTitle')}
          icon={<ShieldCheck size={15} />}
          extra={
            <span className="flex items-center gap-2">
              <span className="text-xs text-slate-400">{gf.enabled ? t('common.on') : t('common.off')}</span>
              <Toggle checked={gf.enabled} loading={guestBusy} onChange={toggleGuest} />
            </span>
          }
        >
          <div className="space-y-3">
            {gf.enabled && remaining != null && remaining > 0 && (
              <p className="text-xs text-amber-500">
                {t('wifi.guestRemaining', { time: fmtUptime(remaining) })}
              </p>
            )}
            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="SSID">
                <Input value={gf.ssid} onChange={(e) => setGf({ ...gf, ssid: e.target.value })} maxLength={32} />
              </Field>
              <Field label={t('net.password')}>
                <PasswordInput value={gf.key} onChange={(v) => setGf({ ...gf, key: v })} placeholder={t('wifi.keyPh')} />
              </Field>
              <Field label={t('wifi.enc')}>
                <Select value={gf.enc} onChange={(e) => setGf({ ...gf, enc: e.target.value })}>
                  {withCurrent(encOptions(t), gf.enc).map((o) => (
                    <option key={o.value} value={o.value}>
                      {o.label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={t('wifi.guestDuration')}>
                <Select value={gf.time} onChange={(e) => setGf({ ...gf, time: e.target.value })}>
                  {withCurrent(guestTimeOptions(t), gf.time).map((o) => (
                    <option key={o.value} value={o.value}>
                      {o.label}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
            <div className="flex flex-wrap gap-x-8">
              <Field label={t('wifi.guestHidden')} inline>
                <Toggle checked={gf.hidden} onChange={(v) => setGf({ ...gf, hidden: v })} />
              </Field>
              <Field label={t('wifi.guestIsolate')} inline>
                <Toggle checked={gf.isolate} onChange={(v) => setGf({ ...gf, isolate: v })} />
              </Field>
            </div>
            <div className="flex items-center justify-between gap-2 border-t border-slate-100 pt-3 dark:border-white/5">
              <span className="text-xs text-slate-400">{t('wifi.guestNote')}</span>
              <Button size="sm" icon={<Save size={13} />} loading={guestSaving} onClick={submitGuest}>
                {t('common.save')}
              </Button>
            </div>
          </div>
        </Card>
      )}
    </div>
  )
}
