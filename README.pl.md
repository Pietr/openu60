<div align="center">

# OpenU60 International (Polski)

**Wielojęzyczna edycja społecznościowa projektu [OpenU60](https://github.com/Yakultt-t/openu60) dla routera mobilnego ZTE U60 Pro (MU5250): English (domyślny), Polski oraz 简体中文 na ekranie dotykowym, panelu WWW, agencie, instalatorach desktopowych i CLI.**

[English](README.md) · Polski · [简体中文](README.zh-CN.md)

</div>

> **Nieoficjalna dystrybucja społecznościowa**: Ten fork (`Pietr/openu60`) jest rozwijany niezależnie od autora oryginału (`Yakultt-t/openu60`) i nie jest powiązany z firmą ZTE ani operatorami sieci komórkowych. Zachowuje oryginalną licencję MIT ([`LICENSE`](LICENSE)).
>
> **Ostrzeżenie dotyczące bezpieczeństwa**: Włączenie ADB, modyfikacja skryptów startowych `/etc/rc.local` i wyłączenie automatycznych aktualizacji FOTA wiążą się z ryzykiem. Zawsze wykonaj kopię zapasową konfiguracji przed instalacją. Projekt **nie modyfikuje** oryginalnych partycji firmware ZTE, bootloadera ani oprogramowania modemu.

## Nowości w OpenU60 International

1. **Obsługa trzech języków**:
   - **English (`en-US`)** — język domyślny po pierwszym uruchomieniu.
   - **Polski (`pl-PL`)** — naturalna polska terminologia techniczna z pełnym zestawem znaków (`ą, ć, ę, ł, ń, ó, ś, ź, ż`).
   - **简体中文 (`zh-CN`)** — pełne oryginalne tłumaczenie chińskie.
2. **Ekran wyboru języka przy pierwszym uruchomieniu**:
   - Wyświetla się tylko raz przy pierwszym starcie (gdy nie ma zapisanego wyboru), z domyślnie zaznaczonym językiem angielskim.
   - Po zatwierdzeniu wybór jest zapisywany na stałe w `/data/openu60/language.json` i nie pojawia się ponownie przy kolejnych uruchomieniach czy restartach.
3. **Wspólna i trwała preferencja języka**:
   - Współdzielona pomiędzy ekranem dotykowym (`openu60-screen`), usługą routera (`zte-agent`) i panelem WWW (`web-admin`).
   - Przetrwa restart routera, restart agenta OpenU60 oraz aktualizacje komponentów (nie jest nadpisywana podczas aktualizacji).
4. **Szybki przełącznik języka na żywo (`EN / PL / 中文`)**:
   - Dostępny z ikoną globusa w panelu WWW oraz w ustawieniach ekranu dotykowego (**Więcej -> Język**).
   - Zmiana języka działa natychmiastowo bez restartu routera ani ponownego logowania.
5. **Obsługa polskich glifów na ekranie dotykowym**:
   - Dodano lekki, podzestawiony font `screen/assets/latin-ext-fallback.ttf` (65 KB, DejaVu Sans), łączony dynamicznie z fabrycznym fontem ZTE dla znaków CJK.

## Obsługiwany sprzęt i firmware

| Element | Wymagania / Stan |
|---|---|
| Router | ZTE U60 Pro (`MU5250`), sprzęt `MU5250_HW1.0` (Qualcomm SDX75, ZWRT / OpenWrt 23.05) |
| Docelowy firmware testowy | Wersja europejska `STD_PL_MU5250V1.0.0B02` |
| Inne warianty | Wersje operatorskie lub chińskie (`B27`/`B31`) nie są gwarantowane (B31 blokuje włączanie ADB z panelu WWW) |

## Instalacja na ZTE U60 Pro

### Metoda 1: Instalator na komputerze (Windows / macOS / Linux)

Pobierz odpowiedni pakiet z zakładki [Releases](https://github.com/Pietr/openu60/releases):
- Windows 10/11: `OpenU60-Installer-Windows.exe`
- macOS (Apple Silicon): `OpenU60-Installer-macOS-arm64.zip`
- Linux x86-64: `OpenU60-Installer-Linux-x64`

Uruchom w terminalu lub klikając dwukrotnie:

```powershell
# Uruchomienie menu interaktywnego (przy pierwszym starcie zapyta o język)
.\OpenU60-Installer-Windows.exe

# Lub bezpośrednie polecenia CLI z wybranym językiem:
.\OpenU60-Installer-Windows.exe --lang pl-PL status
.\OpenU60-Installer-Windows.exe --lang pl-PL backup
.\OpenU60-Installer-Windows.exe --lang pl-PL install
```

Zalecana kolejność kroków w menu instalatora:
1. **Włącz debugowanie USB / ADB** (opcja `1` — wymaga hasła do fabrycznego panelu ZTE).
2. **Wykonaj kopię konfiguracji routera** (opcja `2` — zapisuje UCI, `/zteoverlay` i `/data/openu60` w katalogu domowym `OpenU60-Backups`).
3. *(Opcjonalnie)* **Pełna kopia eMMC** (opcja `3` — ok. 7.6 GB z sumami MD5).
4. **Zainstaluj / Zaktualizuj OpenU60** (opcja `4` — przy aktualizacji zachowuje dotychczasowe hasło i ustawienia).
5. **Wyłącz tryb debugowania** (opcja `7` — przywraca normalny tryb USB tetheringu).

### Metoda 2: Instalacja bezpośrednio z routera (UFI-TOOLS lub SSH/ADB)

Zaimportuj wtyczkę [`desktop/ufi-plugin/SIM随行-OpenU60安装.js`](desktop/ufi-plugin/SIM随行-OpenU60安装.js) w UFI-TOOLS lub uruchom z powłoki root na routerze:

```sh
curl -fsSL -o /tmp/openu60-netinstall.sh \
  https://github.com/Pietr/openu60/releases/download/router-update/openu60-netinstall.sh
OPENU60_LANG=pl-PL sh /tmp/openu60-netinstall.sh status
OPENU60_LANG=pl-PL sh /tmp/openu60-netinstall.sh install intl
```

### Metoda 3: Aplikacja macOS (U60 Toolkit)

Źródła aplikacji SwiftUI znajdują się w [`desktop/U60Toolkit/`](desktop/U60Toolkit/). Przy pierwszym uruchomieniu pojawia się okno wyboru języka (`English` / `Polski` / `简体中文`), a w nagłówku znajduje się stały przełącznik `EN / PL / 中文`.

## Korzystanie i zmiana języka

- **Panel WWW**: `http://192.168.0.1:9090` (kliknij ikonę globusa lub przełącznik `EN / PL / 中文` w pasku górnym).
- **Ekran dotykowy**: Naciśnij **3× przycisk zasilania** na routerze, aby przełączyć między ekranem ZTE a OpenU60. Następnie wejdź w **Więcej -> Język** (ikona globusa).
- **Aktualizacje forka**: W panelu WWW otwórz zakładkę **Urządzenie -> Aktualizacje OpenU60 International**. Router pobiera wyłącznie wydania z forka `Pietr/openu60`, weryfikuje sumę SHA-256 i tworzy kopię konfiguracji przed instalacją.

## Walidacja tłumaczeń i testy lokalne

```sh
# Sprawdzenie spójności kluczy, placeholderów i UTF-8 wszystkich plików JSON
python3 scripts/ci/check_i18n.py

# Budowanie panelu WWW (TypeScript + Vite)
cd web-admin && npm ci && npm run build

# Testy jednostkowe i18n instalatora
cd desktop/openu60-installer && cargo test
```

## Dokumentacja szczegółowa

- [Rozwój projektu (EN)](docs/DEVELOPMENT.md)
- [System lokalizacji (EN)](docs/LOCALIZATION.md)
- [Strategia synchronizacji z upstreamem (EN)](docs/UPSTREAM_SYNC.md)
- [Własny system wydań / Releases (EN)](docs/RELEASES.md)
- [Bezpieczna aktualizacja routera (EN)](docs/UPDATING.md)
- [Dokumentacja angielska (`README.md`)](README.md)
- [Oryginalna dokumentacja chińska (`README.zh-CN.md`)](README.zh-CN.md)
