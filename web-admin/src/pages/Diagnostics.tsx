import { useCallback, useState } from 'react'
import { Activity, RefreshCw, FileText } from 'lucide-react'
import { api } from '../lib/api'
import { usePolledData } from '../lib/hooks'
import {
  Card,
  KV,
  Badge,
  Button,
  Input,
  Spinner,
  ErrorBox,
  PageHeader,
  toast,
} from '../components/ui'
import { useI18n } from '../i18n'

type Status = {
  variant: string
  variant_label: string
  firmware: string
  agent_version: string
  sms: { encryption: string; label: string }
  ims: { registered: boolean | null; label: string }
  dns: { fallback_active: boolean; label: string }
  data_guard?: { enable: number | null; armed: boolean | null; blocking: string | null; label: string }
  usb?: unknown
}

type LogResp = { path: string; lines: string[]; filtered: boolean }

function imsTone(registered: boolean | null): 'green' | 'red' | 'slate' {
  if (registered === true) return 'green'
  if (registered === false) return 'red'
  return 'slate'
}

const FILTERS = ['[ims]', '[dns]', '[data-guard]', '[mms]', '[sms']

export default function DiagnosticsPage() {
  const { t } = useI18n()
  const { data, error, loading, refresh } = usePolledData<Status>(
    () => api.get<Status>('/api/diag/status'),
    5000,
  )

  const [filter, setFilter] = useState('')
  const [log, setLog] = useState<string[]>([])
  const [logLoading, setLogLoading] = useState(false)

  const loadLog = useCallback(async (f: string) => {
    setLogLoading(true)
    try {
      const r = await api.post<LogResp>('/api/diag/log', { lines: 400, filter: f })
      setLog(r.lines)
      if (r.lines.length === 0) toast(t('diag.noMatch'), 'info')
    } catch (e: any) {
      toast(e.message ?? t('diag.readFail'), 'error')
    } finally {
      setLogLoading(false)
    }
  }, [t])

  return (
    <div>
      <PageHeader
        title={t('diag.title')}
        desc={t('diag.desc')}
        extra={
          <Button onClick={refresh} icon={<RefreshCw size={15} />}>
            {t('common.refresh')}
          </Button>
        }
      />

      {error && <ErrorBox error={error} onRetry={refresh} />}
      {!data && loading && <Spinner />}

      {data && (
        <div className="grid gap-4 md:grid-cols-2">
          <Card title={t('diag.verCard')} icon={<Activity size={16} />}>
            <KV
              k={t('diag.variant')}
              v={
                <span className="inline-flex items-center gap-2">
                  <Badge tone="brand">{data.variant_label}</Badge>
                </span>
              }
            />
            <KV k={t('diag.fwString')} v={data.firmware || '--'} mono />
            <KV k={t('diag.agentVer')} v={data.agent_version} mono />
          </Card>

          <Card title={t('diag.healthCard')} icon={<Activity size={16} />}>
            <KV
              k={t('diag.ims')}
              v={<Badge tone={imsTone(data.ims.registered)}>{data.ims.label}</Badge>}
            />
            <KV
              k={t('diag.dns')}
              v={
                <Badge tone={data.dns.fallback_active ? 'yellow' : 'slate'}>
                  {data.dns.label}
                </Badge>
              }
            />
            {data.data_guard && (
              <KV
                k={t('diag.dataGuard')}
                v={
                  <Badge tone={data.data_guard.blocking ? 'red' : 'slate'}>
                    {data.data_guard.label}
                  </Badge>
                }
              />
            )}
            <KV
              k={t('diag.smsEnc')}
              v={
                <Badge tone={data.sms.encryption === 'field' ? 'blue' : 'green'}>
                  {data.sms.label}
                </Badge>
              }
            />
          </Card>
        </div>
      )}

      <Card title={t('diag.logCard')} icon={<FileText size={16} />} className="mt-4">
        <div className="mb-3 flex flex-wrap items-center gap-2">
          <Input
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder={t('diag.filterPh')}
            className="max-w-[200px]"
          />
          <Button onClick={() => loadLog(filter)} icon={<RefreshCw size={15} />}>
            {t('diag.loadLog')}
          </Button>
          {FILTERS.map((f) => (
            <Button
              key={f}
              variant="ghost"
              onClick={() => {
                setFilter(f)
                loadLog(f)
              }}
            >
              {f}
            </Button>
          ))}
          <Button variant="ghost" onClick={() => { setFilter(''); loadLog('') }}>
            {t('common.all')}
          </Button>
        </div>
        {logLoading ? (
          <Spinner text={t('diag.loadingLog')} />
        ) : log.length === 0 ? (
          <p className="text-sm text-slate-500 dark:text-slate-400">
            {t('diag.emptyLog')}
          </p>
        ) : (
          <pre className="max-h-[420px] overflow-auto rounded-lg bg-slate-900 p-3 text-[12px] leading-relaxed text-slate-200">
            {log.join('\n')}
          </pre>
        )}
      </Card>
    </div>
  )
}
