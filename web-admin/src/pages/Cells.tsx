import { useCallback, useEffect, useRef, useState } from 'react'
import {
  Antenna,
  RadioTower,
  Radar,
  Zap,
  Play,
  Square,
  RotateCcw,
  Search,
  Lock,
  LockOpen,
} from 'lucide-react'
import { api, fetchAll } from '../lib/api'
import { useAsync, usePoll } from '../lib/hooks'
import { num, rsrpLevel } from '../lib/format'
import { useI18n } from '../i18n'
import {
  PageHeader,
  Tabs,
  Card,
  Badge,
  Button,
  Field,
  Input,
  Toggle,
  Progress,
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

/* ---------- 频段清单（移植自 iOS BandModels / BandSpecDatabase） ---------- */

const NR_BANDS: [string, string][] = [
  ['1', '2100M'], ['2', '1900M'], ['3', '1800M'], ['5', '850M'], ['7', '2600M'], ['8', '900M'],
  ['12', '700M'], ['20', '800M'], ['25', '1900M'], ['28', '700M'], ['38', '2600M'], ['40', '2300M'],
  ['41', '2500M'], ['48', '3.5G'], ['66', 'AWS-3'], ['71', '600M'], ['77', '3.7G'], ['78', '3.5G'],
  ['79', '4.7G'],
]

const LTE_BANDS: [string, string][] = [
  ['1', '2100M'], ['2', '1900M'], ['3', '1800M'], ['4', 'AWS'], ['5', '850M'], ['7', '2600M'],
  ['8', '900M'], ['12', '700M'], ['13', '700M'], ['14', '700M'], ['17', '700M'], ['20', '800M'],
  ['25', '1900M'], ['26', '850M'], ['28', '700M'], ['29', '700M'], ['30', '2300M'], ['32', '1500M'],
  ['38', '2600M'], ['39', '1900M'], ['40', '2300M'], ['41', '2500M'], ['42', '3.5G'], ['43', '3.7G'],
  ['46', '5.2G'], ['48', '3.5G'], ['66', 'AWS-3'], ['71', '600M'],
]

function BandGrid({
  bands,
  prefix,
  selected,
  onToggle,
}: {
  bands: [string, string][]
  prefix: string
  selected: Set<string>
  onToggle: (b: string) => void
}) {
  return (
    <div className="grid grid-cols-4 gap-1.5 sm:grid-cols-6 lg:grid-cols-7">
      {bands.map(([b, freq]) => {
        const on = selected.has(b)
        return (
          <button
            key={b}
            type="button"
            onClick={() => onToggle(b)}
            className={`rounded-lg border px-1 py-1.5 text-center transition-colors ${
              on
                ? 'border-brand-500 bg-brand-600 text-white shadow-sm'
                : 'border-slate-200/80 bg-slate-50 text-slate-600 hover:border-brand-400 dark:border-white/10 dark:bg-white/5 dark:text-slate-300'
            }`}
          >
            <div className="tabular text-xs font-bold">
              {prefix}
              {b}
            </div>
            <div className={`text-[9px] leading-tight ${on ? 'text-white/70' : 'text-slate-400'}`}>{freq}</div>
          </button>
        )
      })}
    </div>
  )
}

function toggleIn(set: Set<string>, b: string): Set<string> {
  const next = new Set(set)
  if (next.has(b)) next.delete(b)
  else next.add(b)
  return next
}

function sortedStr(set: Set<string>): string {
  return [...set].sort((a, b) => Number(a) - Number(b)).join(',')
}

function BandLockSection() {
  const { t } = useI18n()
  const [nrSel, setNrSel] = useState<Set<string>>(new Set())
  const [lteSel, setLteSel] = useState<Set<string>>(new Set())
  const [busy, setBusy] = useState<'nr' | 'lte' | 'reset' | null>(null)
  const [confirmReset, setConfirmReset] = useState(false)

  const applyNr = async () => {
    if (nrSel.size === 0) {
      toast.error(t('cells.selectNrBand'))
      return
    }
    const bandStr = sortedStr(nrSel)
    setBusy('nr')
    try {
      // 固件要求 NSA / SA 分别下发（同 iOS 实现）
      await api.post('/api/cell/band/nr', { nr5g_type: 'nsa', nr5g_band: bandStr })
      await api.post('/api/cell/band/nr', { nr5g_type: 'sa', nr5g_band: bandStr })
      toast.success(t('cells.nrLocked', { bands: bandStr.replace(/,/g, ' / n') }))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const applyLte = async () => {
    if (lteSel.size === 0) {
      toast.error(t('cells.selectLteBand'))
      return
    }
    const bandStr = sortedStr(lteSel)
    setBusy('lte')
    try {
      await api.post('/api/cell/band/lte', {
        is_lte_band: '1',
        lte_band_mask: bandStr,
        is_gw_band: '0',
        gw_band_mask: '',
      })
      toast.success(t('cells.lteLocked', { bands: bandStr.replace(/,/g, ' / B') }))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const doReset = async () => {
    setBusy('reset')
    try {
      await api.post('/api/cell/band/reset')
      setNrSel(new Set())
      setLteSel(new Set())
      setConfirmReset(false)
      toast.success(t('cells.bandResetOk'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  return (
    <div className="space-y-3">
      <Card
        title={t('cells.nrBands')}
        icon={<Antenna size={15} />}
        extra={
          <div className="flex gap-2">
            <Button size="sm" variant="ghost" onClick={() => setNrSel(new Set(NR_BANDS.map(([b]) => b)))}>
              {t('common.selectAll')}
            </Button>
            <Button size="sm" variant="ghost" onClick={() => setNrSel(new Set())}>
              {t('common.clear')}
            </Button>
            <Button size="sm" loading={busy === 'nr'} onClick={applyNr}>
              {t('cells.lockNr')}
            </Button>
          </div>
        }
      >
        <BandGrid bands={NR_BANDS} prefix="n" selected={nrSel} onToggle={(b) => setNrSel((s) => toggleIn(s, b))} />
        <p className="mt-2 text-xs text-slate-400">{t('cells.nrNsaSaHint')}</p>
      </Card>

      <Card
        title={t('cells.lteBands')}
        icon={<Antenna size={15} />}
        extra={
          <div className="flex gap-2">
            <Button size="sm" variant="ghost" onClick={() => setLteSel(new Set(LTE_BANDS.map(([b]) => b)))}>
              {t('common.selectAll')}
            </Button>
            <Button size="sm" variant="ghost" onClick={() => setLteSel(new Set())}>
              {t('common.clear')}
            </Button>
            <Button size="sm" loading={busy === 'lte'} onClick={applyLte}>
              {t('cells.lockLte')}
            </Button>
          </div>
        }
      >
        <BandGrid bands={LTE_BANDS} prefix="B" selected={lteSel} onToggle={(b) => setLteSel((s) => toggleIn(s, b))} />
      </Card>

      <Card>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-sm text-slate-500 dark:text-slate-400">
            {t('cells.bandResetDesc')}
          </p>
          <Button variant="danger" icon={<RotateCcw size={13} />} onClick={() => setConfirmReset(true)}>
            {t('cells.bandResetBtn')}
          </Button>
        </div>
      </Card>

      <ConfirmModal
        open={confirmReset}
        onClose={() => setConfirmReset(false)}
        onConfirm={doReset}
        loading={busy === 'reset'}
        title={t('cells.bandResetTitle')}
        danger
        confirmText={t('common.reset')}
        message={t('cells.bandResetMsg')}
      />
    </div>
  )
}

/* ---------- 小区锁 ---------- */

interface Neighbor {
  type: 'NR' | 'LTE'
  pci: string
  earfcn: string
  band: string
  rsrp: string
}

function CellLockSection() {
  const { t } = useI18n()
  const { data: sig, refresh } = useAsync(() => api.get('/api/network/signal'))
  const [nrPci, setNrPci] = useState('')
  const [nrArfcn, setNrArfcn] = useState('')
  const [nrBand, setNrBand] = useState('')
  const [ltePci, setLtePci] = useState('')
  const [lteEarfcn, setLteEarfcn] = useState('')
  const [busy, setBusy] = useState<'nr' | 'lte' | 'reset' | null>(null)
  const [confirmReset, setConfirmReset] = useState(false)
  const [scanning, setScanning] = useState(false)
  const [nbrs, setNbrs] = useState<Neighbor[] | null>(null)
  const scanAttempts = useRef(0)

  const cur = {
    nrPci: str(sig?.nr_pci) || str(sig?.nr5g_pci),
    nrArfcn: str(sig?.nr_earfcn) || str(sig?.nr5g_earfcn) || str(sig?.nr5g_action_channel),
    nrBand: str(sig?.nr_band) || str(sig?.nr5g_band) || str(sig?.nr5g_action_band),
    ltePci: str(sig?.lte_pci),
    lteEarfcn: str(sig?.lte_earfcn) || str(sig?.wan_active_channel),
    lteBand: str(sig?.lte_band) || str(sig?.wan_active_band),
  }

  const lockNr = async () => {
    if (!nrPci.trim() || !nrArfcn.trim()) {
      toast.error(t('cells.needPciArfcn'))
      return
    }
    setBusy('nr')
    try {
      const body: Record<string, string> = { pci: nrPci.trim(), earfcn: nrArfcn.trim() }
      if (nrBand.trim()) body.band = nrBand.trim()
      await api.post('/api/cell/lock/nr', body)
      toast.success(t('cells.nrCellLocked'))
      setTimeout(() => refresh(), 3000)
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const lockLte = async () => {
    if (!ltePci.trim() || !lteEarfcn.trim()) {
      toast.error(t('cells.needPciEarfcn'))
      return
    }
    setBusy('lte')
    try {
      await api.post('/api/cell/lock/lte', { pci: ltePci.trim(), earfcn: lteEarfcn.trim() })
      toast.success(t('cells.lteCellLocked'))
      setTimeout(() => refresh(), 3000)
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const doReset = async () => {
    setBusy('reset')
    try {
      await api.post('/api/cell/lock/reset')
      setConfirmReset(false)
      toast.success(t('cells.cellResetOk'))
      setTimeout(() => refresh(), 3000)
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const scanNeighbors = async () => {
    setScanning(true)
    setNbrs(null)
    scanAttempts.current = 0
    try {
      await api.post('/api/cell/neighbors/scan')
      toast.info(t('cells.scanningNbrs'))
    } catch (e: any) {
      toast.error(e.message)
      setScanning(false)
    }
  }

  // 轮询邻区结果
  usePoll(
    async () => {
      scanAttempts.current += 1
      const r = await fetchAll({
        nr: () => api.get('/api/cell/neighbors/nr'),
        lte: () => api.get('/api/cell/neighbors/lte'),
      })
      const out: Neighbor[] = []
      const collect = (raw: any, type: 'NR' | 'LTE') => {
        const list = Array.isArray(raw?.cell_list) ? raw.cell_list : []
        for (const c of list) {
          out.push({
            type,
            pci: str(c?.pci),
            earfcn: str(c?.earfcn),
            band: str(c?.band),
            rsrp: str(c?.rsrp),
          })
        }
      }
      if (r.nr) collect(r.nr, 'NR')
      if (r.lte) collect(r.lte, 'LTE')
      if (out.length > 0) {
        setNbrs(out)
        setScanning(false)
        toast.success(t('cells.foundNbrs', { n: out.length }))
      } else if (scanAttempts.current >= 6) {
        setScanning(false)
        setNbrs([])
        toast.info(t('cells.noNbrsToast'))
      }
    },
    3000,
    scanning,
  )

  const fillLock = (n: Neighbor) => {
    if (n.type === 'NR') {
      setNrPci(n.pci)
      setNrArfcn(n.earfcn)
      setNrBand(n.band.replace(/^n/i, ''))
      toast.info(t('cells.filledNr'))
    } else {
      setLtePci(n.pci)
      setLteEarfcn(n.earfcn)
      toast.info(t('cells.filledLte'))
    }
    window.scrollTo({ top: 0, behavior: 'smooth' })
  }

  return (
    <div className="space-y-3">
      <Card title={t('cells.currentCell')} icon={<RadioTower size={15} />}>
        <dl className="grid gap-x-6 divide-y divide-slate-100 sm:grid-cols-2 sm:divide-y-0 dark:divide-white/5">
          <div className="divide-y divide-slate-100 dark:divide-white/5">
            <KV k="NR PCI / ARFCN" v={`${cur.nrPci || '--'} / ${cur.nrArfcn || '--'}`} mono />
            <KV k={t('cells.nrBand')} v={cur.nrBand ? `n${cur.nrBand.replace(/^n/i, '')}` : '--'} />
          </div>
          <div className="divide-y divide-slate-100 dark:divide-white/5">
            <KV k="LTE PCI / EARFCN" v={`${cur.ltePci || '--'} / ${cur.lteEarfcn || '--'}`} mono />
            <KV k={t('cells.lteBand')} v={cur.lteBand ? `B${cur.lteBand.replace(/^b/i, '')}` : '--'} />
          </div>
        </dl>
      </Card>

      <div className="grid gap-3 lg:grid-cols-2">
        <Card title={t('cells.nrLock')} icon={<Lock size={15} />}>
          <div className="space-y-3">
            <div className="grid grid-cols-2 gap-3">
              <Field label="PCI">
                <Input
                  value={nrPci}
                  onChange={(e) => setNrPci(e.target.value)}
                  placeholder={t('cells.pciPh')}
                  inputMode="numeric"
                  className="tabular font-mono"
                />
              </Field>
              <Field label="ARFCN">
                <Input
                  value={nrArfcn}
                  onChange={(e) => setNrArfcn(e.target.value)}
                  placeholder={t('cells.arfcnPh')}
                  inputMode="numeric"
                  className="tabular font-mono"
                />
              </Field>
            </div>
            <Field label={t('cells.bandOpt')} hint={t('cells.bandOptHint')}>
              <Input
                value={nrBand}
                onChange={(e) => setNrBand(e.target.value)}
                placeholder={t('cells.bandOptPh')}
                inputMode="numeric"
                className="tabular font-mono"
              />
            </Field>
            <Button icon={<Lock size={13} />} loading={busy === 'nr'} onClick={lockNr}>
              {t('cells.lockNrBtn')}
            </Button>
          </div>
        </Card>

        <Card title={t('cells.lteLock')} icon={<Lock size={15} />}>
          <div className="space-y-3">
            <div className="grid grid-cols-2 gap-3">
              <Field label="PCI">
                <Input
                  value={ltePci}
                  onChange={(e) => setLtePci(e.target.value)}
                  placeholder={t('cells.pciPh')}
                  inputMode="numeric"
                  className="tabular font-mono"
                />
              </Field>
              <Field label="EARFCN">
                <Input
                  value={lteEarfcn}
                  onChange={(e) => setLteEarfcn(e.target.value)}
                  placeholder={t('cells.earfcnPh')}
                  inputMode="numeric"
                  className="tabular font-mono"
                />
              </Field>
            </div>
            <div className="flex gap-2">
              <Button icon={<Lock size={13} />} loading={busy === 'lte'} onClick={lockLte}>
                {t('cells.lockLteBtn')}
              </Button>
              <Button variant="danger" icon={<LockOpen size={13} />} onClick={() => setConfirmReset(true)}>
                {t('cells.resetCellBtn')}
              </Button>
            </div>
          </div>
        </Card>
      </div>

      <Card
        title={t('cells.nbrScan')}
        icon={<Search size={15} />}
        extra={
          <Button size="sm" icon={<Search size={13} />} loading={scanning} onClick={scanNeighbors}>
            {nbrs ? t('net.rescan') : t('cells.scanNbrBtn')}
          </Button>
        }
      >
        {scanning && <Spinner text={t('cells.scanningNbrShort')} />}
        {!scanning && nbrs == null && (
          <EmptyState icon={<Search size={22} />} text={t('cells.nbrHint')} />
        )}
        {!scanning && nbrs != null && nbrs.length === 0 && <EmptyState text={t('cells.noNbrFound')} />}
        {!scanning && nbrs != null && nbrs.length > 0 && (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead>
                <tr className="text-left text-xs text-slate-400">
                  <th className="pb-2 font-medium">{t('cells.colType')}</th>
                  <th className="pb-2 font-medium">PCI</th>
                  <th className="pb-2 font-medium">{t('cells.colBand')}</th>
                  <th className="pb-2 font-medium">ARFCN / EARFCN</th>
                  <th className="pb-2 font-medium">RSRP</th>
                  <th className="pb-2 text-right font-medium">{t('cells.colAction')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-white/5">
                {nbrs.map((n, i) => {
                  const lv = rsrpLevel(num(n.rsrp))
                  return (
                    <tr key={`${n.type}-${n.pci}-${n.earfcn}-${i}`}>
                      <td className="py-2 pr-2">
                        <Badge tone={n.type === 'NR' ? 'brand' : 'blue'}>{n.type}</Badge>
                      </td>
                      <td className="tabular py-2 pr-2 font-mono text-[13px]">{n.pci || '--'}</td>
                      <td className="tabular py-2 pr-2">{n.band || '--'}</td>
                      <td className="tabular py-2 pr-2 font-mono text-[13px]">{n.earfcn || '--'}</td>
                      <td className={`tabular py-2 pr-2 font-medium ${lv.color}`}>
                        {n.rsrp ? `${n.rsrp} dBm` : '--'}
                      </td>
                      <td className="py-2 text-right">
                        <Button size="sm" variant="secondary" onClick={() => fillLock(n)}>
                          {t('cells.lockBtn')}
                        </Button>
                      </td>
                    </tr>
                  )
                })}
              </tbody>
            </table>
          </div>
        )}
      </Card>

      <ConfirmModal
        open={confirmReset}
        onClose={() => setConfirmReset(false)}
        onConfirm={doReset}
        loading={busy === 'reset'}
        title={t('cells.resetCellTitle')}
        danger
        confirmText={t('common.reset')}
        message={t('cells.resetCellMsg')}
      />
    </div>
  )
}

/* ---------- 信号检测 ---------- */

interface DetectResult {
  type: string
  band: string
  earfcn: string
  pci: string
  rsrp: string
  rsrq: string
  sinr: string
}

function SignalDetectSection() {
  const { t } = useI18n()
  const [running, setRunning] = useState(false)
  const [progress, setProgress] = useState(0)
  const [results, setResults] = useState<DetectResult[] | null>(null)
  const [busy, setBusy] = useState(false)

  const fetchResults = useCallback(async () => {
    try {
      const r = await api.get('/api/cell/signal-detect/results')
      const list = Array.isArray(r?.record_list) ? r.record_list : []
      const parsed: DetectResult[] = list.map((it: any) => ({
        type: str(it?.type) || '--',
        band: str(it?.band),
        earfcn: str(it?.earfcn),
        pci: str(it?.pci),
        rsrp: str(it?.rsrp),
        rsrq: str(it?.rsrq),
        sinr: str(it?.sinr),
      }))
      parsed.sort((a, b) => (num(b.rsrp) ?? -999) - (num(a.rsrp) ?? -999))
      setResults(parsed)
    } catch {
      /* 结果可能尚未生成 */
    }
  }, [])

  const start = async () => {
    setBusy(true)
    try {
      await api.post('/api/cell/signal-detect/start')
      setRunning(true)
      setProgress(0)
      setResults(null)
      toast.info(t('cells.detectStarted'))
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(false)
    }
  }

  const stop = async () => {
    setBusy(true)
    try {
      await api.post('/api/cell/signal-detect/stop')
      setRunning(false)
      toast.success(t('cells.detectStopped'))
      await fetchResults()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(false)
    }
  }

  // 轮询进度
  usePoll(
    async () => {
      try {
        const r = await api.get('/api/cell/signal-detect/progress')
        const p = num(r?.progress) ?? 0
        setProgress(p)
        if (p >= 100) {
          setRunning(false)
          await fetchResults()
          toast.success(t('cells.detectDone'))
        }
      } catch {
        /* 轮询错误静默 */
      }
    },
    2000,
    running,
  )

  return (
    <div className="space-y-3">
      <Card title={t('cells.detectCard')} icon={<Radar size={15} />}>
        {running ? (
          <div className="space-y-3">
            <div className="flex items-center justify-between text-sm">
              <span className="text-slate-500 dark:text-slate-400">{t('cells.detectProg')}</span>
              <span className="tabular font-semibold text-brand-500">{progress}%</span>
            </div>
            <Progress value={progress} />
            <p className="text-xs text-slate-400">{t('cells.detectWarn')}</p>
            <Button variant="danger" icon={<Square size={13} />} loading={busy} onClick={stop}>
              {t('cells.detectStop')}
            </Button>
          </div>
        ) : (
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-sm text-slate-500 dark:text-slate-400">
              {t('cells.detectDesc')}
            </p>
            <Button icon={<Play size={13} />} loading={busy} onClick={start}>
              {t('cells.detectStart')}
            </Button>
          </div>
        )}
      </Card>

      {results != null && (
        <Card
          title={t('cells.detectResults')}
          icon={<Radar size={15} />}
          extra={results.length > 0 ? <Badge tone="brand">{t('cells.cellCount', { n: results.length })}</Badge> : undefined}
        >
          {results.length === 0 ? (
            <EmptyState text={t('cells.noDetectRes')} />
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-sm">
                <thead>
                  <tr className="text-left text-xs text-slate-400">
                    <th className="pb-2 font-medium">{t('cells.colType')}</th>
                    <th className="pb-2 font-medium">{t('cells.colBand')}</th>
                    <th className="pb-2 font-medium">PCI</th>
                    <th className="pb-2 font-medium">ARFCN / EARFCN</th>
                    <th className="pb-2 font-medium">RSRP</th>
                    <th className="pb-2 font-medium">RSRQ</th>
                    <th className="pb-2 font-medium">SINR</th>
                    <th className="pb-2 font-medium">{t('cells.colAdvice')}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 dark:divide-white/5">
                  {results.map((r, i) => {
                    const lv = rsrpLevel(num(r.rsrp))
                    return (
                      <tr key={`${r.type}-${r.pci}-${r.earfcn}-${i}`}>
                        <td className="py-2 pr-2">
                          <Badge tone={r.type.toUpperCase().includes('NR') || r.type.includes('5G') ? 'brand' : 'blue'}>
                            {r.type}
                          </Badge>
                        </td>
                        <td className="tabular py-2 pr-2">{r.band || '--'}</td>
                        <td className="tabular py-2 pr-2 font-mono text-[13px]">{r.pci || '--'}</td>
                        <td className="tabular py-2 pr-2 font-mono text-[13px]">{r.earfcn || '--'}</td>
                        <td className={`tabular py-2 pr-2 font-medium ${lv.color}`}>
                          {r.rsrp ? `${r.rsrp} dBm` : '--'}
                        </td>
                        <td className="tabular py-2 pr-2">{r.rsrq ? `${r.rsrq} dB` : '--'}</td>
                        <td className="tabular py-2 pr-2">{r.sinr ? `${r.sinr} dB` : '--'}</td>
                        <td className="py-2">{i === 0 ? <Badge tone="green">{t('cells.bestBadge')}</Badge> : ''}</td>
                      </tr>
                    )
                  })}
                </tbody>
              </table>
            </div>
          )}
        </Card>
      )}
    </div>
  )
}

/* ---------- STC 智能基站连接 ---------- */

function StcSection() {
  const { t } = useI18n()
  const { data, error, loading, refresh } = useAsync(() =>
    fetchAll({
      params: () => api.get('/api/cell/stc/params'),
      status: () => api.get('/api/cell/stc/status'),
    }),
  )
  const [form, setForm] = useState({ lteTimer: '', nrsaTimer: '', lteMax: '', nrsaMax: '' })
  const [formInit, setFormInit] = useState(false)
  const [busy, setBusy] = useState<'save' | 'toggle' | 'reset' | null>(null)
  const [confirmReset, setConfirmReset] = useState(false)

  const enabled =
    truthy(data?.status?.stc_enable) || truthy(data?.status?.status) || truthy(data?.params?.stc_enable)

  useEffect(() => {
    if (data?.params && !formInit) {
      setForm({
        lteTimer: str(data.params.lte_collect_timer),
        nrsaTimer: str(data.params.nrsa_collect_timer),
        lteMax: str(data.params.lte_whitelist_max),
        nrsaMax: str(data.params.nrsa_whitelist_max),
      })
      setFormInit(true)
    }
  }, [data, formInit])

  const toggle = async (v: boolean) => {
    setBusy('toggle')
    try {
      await api.post(v ? '/api/cell/stc/enable' : '/api/cell/stc/disable')
      toast.success(v ? t('cells.stcOn') : t('cells.stcOff'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
      await refresh()
    } finally {
      setBusy(null)
    }
  }

  const save = async () => {
    setBusy('save')
    try {
      await api.put('/api/cell/stc/params', {
        lte_collect_timer: form.lteTimer,
        nrsa_collect_timer: form.nrsaTimer,
        lte_whitelist_max: form.lteMax,
        nrsa_whitelist_max: form.nrsaMax,
      })
      toast.success(t('cells.stcSaved'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  const doReset = async () => {
    setBusy('reset')
    try {
      await api.post('/api/cell/stc/reset')
      setConfirmReset(false)
      toast.success(t('cells.stcReset'))
      await refresh()
    } catch (e: any) {
      toast.error(e.message)
    } finally {
      setBusy(null)
    }
  }

  if (loading && !data) return <Spinner />
  if (error && !data) return <ErrorBox error={error} onRetry={refresh} />

  return (
    <div className="space-y-3">
      <Card title={t('cells.stcStatus')} icon={<Zap size={15} />}>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <span className="text-sm text-slate-500 dark:text-slate-400">{t('cells.stcLabel')}</span>
            {enabled ? <Badge tone="green">{t('common.enabled')}</Badge> : <Badge>{t('common.disabled')}</Badge>}
          </div>
          <div className="flex items-center gap-2">
            <Toggle checked={enabled} loading={busy === 'toggle'} onChange={toggle} />
            <Button variant="danger" size="sm" icon={<RotateCcw size={12} />} onClick={() => setConfirmReset(true)}>
              {t('cells.resetWhitelist')}
            </Button>
          </div>
        </div>
        <p className="mt-2 text-xs text-slate-400">
          {t('cells.stcDesc')}
        </p>
      </Card>

      <Card title={t('cells.stcParams')} icon={<Zap size={15} />}>
        <div className="grid grid-cols-2 gap-3">
          <Field label={t('cells.lteTimer')}>
            <Input
              value={form.lteTimer}
              onChange={(e) => setForm({ ...form, lteTimer: e.target.value })}
              inputMode="numeric"
              className="tabular font-mono"
            />
          </Field>
          <Field label={t('cells.nrsaTimer')}>
            <Input
              value={form.nrsaTimer}
              onChange={(e) => setForm({ ...form, nrsaTimer: e.target.value })}
              inputMode="numeric"
              className="tabular font-mono"
            />
          </Field>
          <Field label={t('cells.lteMax')}>
            <Input
              value={form.lteMax}
              onChange={(e) => setForm({ ...form, lteMax: e.target.value })}
              inputMode="numeric"
              className="tabular font-mono"
            />
          </Field>
          <Field label={t('cells.nrsaMax')}>
            <Input
              value={form.nrsaMax}
              onChange={(e) => setForm({ ...form, nrsaMax: e.target.value })}
              inputMode="numeric"
              className="tabular font-mono"
            />
          </Field>
        </div>
        <div className="mt-3">
          <Button loading={busy === 'save'} onClick={save}>
            {t('cells.saveParams')}
          </Button>
        </div>
      </Card>

      <ConfirmModal
        open={confirmReset}
        onClose={() => setConfirmReset(false)}
        onConfirm={doReset}
        loading={busy === 'reset'}
        title={t('cells.stcResetTitle')}
        danger
        confirmText={t('common.reset')}
        message={t('cells.stcResetMsg')}
      />
    </div>
  )
}

/* ---------- 页面 ---------- */

export default function Cells() {
  const { t } = useI18n()
  const [tab, setTab] = useState('band')
  return (
    <div className="space-y-4">
      <PageHeader title={t('cells.title')} desc={t('cells.desc')} />
      <Tabs
        active={tab}
        onChange={setTab}
        tabs={[
          { key: 'band', label: t('cells.tabBand'), icon: <Antenna size={14} /> },
          { key: 'cell', label: t('cells.tabCell'), icon: <RadioTower size={14} /> },
          { key: 'detect', label: t('cells.tabDetect'), icon: <Radar size={14} /> },
          { key: 'stc', label: t('cells.tabStc'), icon: <Zap size={14} /> },
        ]}
      />
      {tab === 'band' && <BandLockSection />}
      {tab === 'cell' && <CellLockSection />}
      {tab === 'detect' && <SignalDetectSection />}
      {tab === 'stc' && <StcSection />}
    </div>
  )
}
