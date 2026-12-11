import React, { createContext, useCallback, useContext, useEffect, useState } from 'react'
import { Globe, Check } from 'lucide-react'
import enUs from '../../../locales/web-admin/en-US.json'
import plPl from '../../../locales/web-admin/pl-PL.json'
import zhCn from '../../../locales/web-admin/zh-CN.json'
import { api, getToken } from '../lib/api'

export type Lang = 'en-US' | 'pl-PL' | 'zh-CN'

const STORAGE_KEY = 'openu60_lang'
const CONFIGURED_KEY = 'openu60_lang_configured'

const CATALOGS: Record<Lang, Record<string, string>> = {
  'en-US': enUs,
  'pl-PL': plPl,
  'zh-CN': zhCn,
}

export const LANGUAGES: { code: Lang; short: string; label: string }[] = [
  { code: 'en-US', short: 'EN', label: 'English' },
  { code: 'pl-PL', short: 'PL', label: 'Polski' },
  { code: 'zh-CN', short: '中文', label: '简体中文' },
]

export function normalizeLang(raw: unknown): Lang {
  const s = String(raw ?? '')
    .trim()
    .toLowerCase()
  if (s === 'pl' || s === 'pl-pl' || s === 'polish') return 'pl-PL'
  if (s === 'zh' || s === 'zh-cn' || s === 'zh_cn' || s === 'cn' || s === 'chinese') return 'zh-CN'
  return 'en-US'
}

function loadInitialLang(): Lang {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (saved) return normalizeLang(saved)
  } catch {
    /* ignore storage errors */
  }
  return 'en-US'
}

let activeLang: Lang = loadInitialLang()

export function getActiveLang(): Lang {
  return activeLang
}

export function tFor(lang: Lang, key: string, vars?: Record<string, string | number>): string {
  const table = CATALOGS[lang] ?? enUs
  let text = table[key] ?? (enUs as Record<string, string>)[key] ?? key
  if (vars) {
    for (const [k, v] of Object.entries(vars)) {
      text = text.split(`{${k}}`).join(String(v))
    }
  }
  return text
}

export function tGlobal(key: string, vars?: Record<string, string | number>): string {
  return tFor(activeLang, key, vars)
}

interface I18nCtxValue {
  lang: Lang
  configured: boolean
  setLanguage: (next: Lang, persistRemote?: boolean) => Promise<void>
  syncAfterLogin: () => Promise<void>
  t: (key: string, vars?: Record<string, string | number>) => string
}

const I18nCtx = createContext<I18nCtxValue | null>(null)

export function I18nProvider({ children }: { children: React.ReactNode }) {
  const [lang, setLang] = useState<Lang>(() => loadInitialLang())
  const [configured, setConfigured] = useState<boolean>(() => {
    try {
      return localStorage.getItem(CONFIGURED_KEY) === '1'
    } catch {
      return true
    }
  })
  const [pendingFirstRunSync, setPendingFirstRunSync] = useState(false)

  useEffect(() => {
    activeLang = lang
    document.documentElement.lang = lang
    document.title = tFor(lang, 'app.title')
  }, [lang])

  useEffect(() => {
    let cancelled = false
    api
      .get<{ language?: string; configured?: boolean }>('/api/system/language')
      .then((res) => {
        if (cancelled || !res) return
        if (res.configured) {
          const remote = normalizeLang(res.language)
          activeLang = remote
          setLang(remote)
          setConfigured(true)
          try {
            localStorage.setItem(STORAGE_KEY, remote)
            localStorage.setItem(CONFIGURED_KEY, '1')
          } catch {
            /* ignore */
          }
        } else {
          const hasLocal = (() => {
            try {
              return localStorage.getItem(CONFIGURED_KEY) === '1'
            } catch {
              return false
            }
          })()
          if (!hasLocal) setConfigured(false)
        }
      })
      .catch(() => {
        /* stay with local default en-US */
      })
    return () => {
      cancelled = true
    }
  }, [])

  const setLanguage = useCallback(async (next: Lang, persistRemote = true) => {
    activeLang = next
    setLang(next)
    setConfigured(true)
    try {
      localStorage.setItem(STORAGE_KEY, next)
      localStorage.setItem(CONFIGURED_KEY, '1')
    } catch {
      /* ignore */
    }
    if (persistRemote) {
      if (getToken()) {
        try {
          await api.put('/api/system/language', { language: next, configured: true })
          setPendingFirstRunSync(false)
        } catch {
          setPendingFirstRunSync(true)
        }
      } else {
        setPendingFirstRunSync(true)
      }
    }
  }, [])

  const syncAfterLogin = useCallback(async () => {
    if (!getToken()) return
    if (pendingFirstRunSync) {
      try {
        await api.put('/api/system/language', { language: activeLang, configured: true })
        setPendingFirstRunSync(false)
        return
      } catch {
        /* ignore */
      }
    }
    try {
      const res = await api.get<{ language?: string; configured?: boolean }>('/api/system/language')
      if (res?.configured) {
        const remote = normalizeLang(res.language)
        activeLang = remote
        setLang(remote)
        setConfigured(true)
        localStorage.setItem(STORAGE_KEY, remote)
        localStorage.setItem(CONFIGURED_KEY, '1')
      } else {
        await api.put('/api/system/language', { language: activeLang, configured: true })
      }
    } catch {
      /* ignore */
    }
  }, [pendingFirstRunSync])

  const t = useCallback(
    (key: string, vars?: Record<string, string | number>) => tFor(lang, key, vars),
    [lang],
  )

  return (
    <I18nCtx.Provider value={{ lang, configured, setLanguage, syncAfterLogin, t }}>
      {children}
      {!configured && <FirstRunLanguageModal onConfirm={(picked) => void setLanguage(picked, true)} />}
    </I18nCtx.Provider>
  )
}

export function useI18n(): I18nCtxValue {
  const ctx = useContext(I18nCtx)
  if (!ctx) {
    return {
      lang: activeLang,
      configured: true,
      setLanguage: async () => {},
      syncAfterLogin: async () => {},
      t: (k, v) => tFor(activeLang, k, v),
    }
  }
  return ctx
}

export function LanguageSwitcher({ compact = false }: { compact?: boolean }) {
  const { lang, setLanguage } = useI18n()
  return (
    <div
      className={`inline-flex items-center gap-1 rounded-xl border border-slate-200/80 bg-slate-100/80 p-0.5 dark:border-white/10 dark:bg-white/5 ${
        compact ? '' : 'px-1'
      }`}
      aria-label="Language switcher"
    >
      <Globe size={13} className="ml-1.5 mr-0.5 shrink-0 text-slate-400" />
      {LANGUAGES.map((item) => {
        const active = lang === item.code
        return (
          <button
            key={item.code}
            type="button"
            onClick={() => void setLanguage(item.code, true)}
            title={item.label}
            className={`rounded-lg px-2 py-1 text-xs font-medium transition-colors ${
              active
                ? 'bg-white text-brand-600 shadow-sm dark:bg-surface-800 dark:text-brand-300'
                : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200'
            }`}
          >
            {item.short}
          </button>
        )
      })}
    </div>
  )
}

function FirstRunLanguageModal({ onConfirm }: { onConfirm: (lang: Lang) => void }) {
  const [selected, setSelected] = useState<Lang>('en-US')

  return (
    <div className="fixed inset-0 z-[70] flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm">
      <div className="w-full max-w-sm rounded-3xl border border-slate-200/80 bg-white p-6 shadow-2xl dark:border-white/10 dark:bg-surface-900">
        <div className="mb-5 flex flex-col items-center text-center">
          <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl bg-brand-600/15 text-brand-500">
            <Globe size={24} />
          </div>
          <h2 className="text-lg font-bold text-slate-800 dark:text-white">
            {tFor(selected, 'lang.setup.title')}
          </h2>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
            {tFor(selected, 'lang.setup.subtitle')}
          </p>
        </div>

        <div className="space-y-2">
          {LANGUAGES.map((item) => {
            const isSel = selected === item.code
            return (
              <button
                key={item.code}
                type="button"
                onClick={() => setSelected(item.code)}
                className={`flex w-full items-center justify-between rounded-2xl border px-4 py-3 text-left transition-all ${
                  isSel
                    ? 'border-brand-500 bg-brand-600/10 text-slate-900 dark:bg-brand-500/15 dark:text-white'
                    : 'border-slate-200/80 text-slate-700 hover:border-brand-400 dark:border-white/10 dark:text-slate-200'
                }`}
              >
                <div className="flex items-center gap-3">
                  <span
                    className={`inline-flex h-7 w-10 items-center justify-center rounded-lg text-xs font-bold ${
                      isSel
                        ? 'bg-brand-600 text-white'
                        : 'bg-slate-200/80 text-slate-600 dark:bg-white/10 dark:text-slate-300'
                    }`}
                  >
                    {item.short}
                  </span>
                  <span className="font-medium">{item.label}</span>
                </div>
                {isSel && <Check size={16} className="text-brand-500" />}
              </button>
            )
          })}
        </div>

        <button
          type="button"
          onClick={() => onConfirm(selected)}
          className="mt-5 w-full rounded-xl bg-brand-600 py-2.5 text-sm font-semibold text-white shadow-lg shadow-brand-600/25 transition-colors hover:bg-brand-500"
        >
          {tFor(selected, 'lang.setup.confirm')}
        </button>
      </div>
    </div>
  )
}
