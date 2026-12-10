# Mihomo Controller (Rust + React)

Ультра-лёгкая веб-панель управления **Mihomo (Clash Meta)** для роутеров **Keenetic (`aarch64`, Entware + XKeen)**, переписанная на **Rust (Axum + Tokio)** и **React (TypeScript + Vite)**. Модуль ByeDPI переведён в режим лёгкой заглушки.

---

## 📊 Сравнение потребления ресурсов (Node.js v1.x vs Rust + React v2.0)

Ниже приведены ориентировочные значения нагрузки на роутер **Keenetic (`aarch64`, Entware + XKeen)**:

| Параметр | Было (Node.js v1.x) | Стало (Rust + React v2.0) |
|---|---|---|
| **ОЗУ контроллера (простой / фон)** | `~35–70 МБ` RSS (`server.js` + `updater.js` + V8) | **`~4–8 МБ` RSS** (один нативный бинарник, 2 потока Tokio) |
| **ОЗУ при открытой панели и стримах** | `~60–110 МБ` RSS (пики V8 GC) | **`~8–14 МБ` RSS** (без GC-пиков) |
| **CPU в простое / фоне** | `~1–3%` (частые спауны `ndmq`, `ip neigh`, `curl`) | **`< 0.2–0.5%`** (прямое чтение `/proc/*` и локальный HTTP RCI) |
| **CPU при активном UI / Web-стримах** | `~3–8%` | **`~1–3%`** |
| **CPU на пике** | `~15–25%` (серии `curl` и форки процессов) | **`~2–4%`** (бэкенд ByeDPI вырезан в заглушку) |
| **Место на Entware / USB** | `~60+ МБ` (`node` + `server.js` + `public/`) | **`~3.54 МБ`** (`dist/mihomo-controller-aarch64` со встроенным gzip UI) |
| **Размер веб-интерфейса (Gzip)** | `~550+ КБ` + внешние CDN (CodeMirror, Chart.js) | **`~68 КБ` gzip** полностью оффлайн (без CDN) |
| **Логи панели на диске и в ОЗУ** | До 10 000 строк в ОЗУ + файлы до 10 МБ | Кольцевой буфер **1 000 строк** + ротация файла на **2 МБ** |

### Суммарное потребление ОЗУ всего стека
- **Веб-контроллер (`mihomo-controller`)**: `~4–14 МБ`
- **Ядро Mihomo (`config.yaml` на `.mrs` rule-sets, без тяжёлых `.dat`/`.mmdb`)**: `~35–65 МБ`
- **Итого стек контроллер + Mihomo**: **`~40–80 МБ` RAM** (на роутерах с 512 МБ – 1 ГБ ОЗУ остаётся максимальный запас для KeeneticOS и Wi-Fi).

> Бэкенд **ByeDPI** вырезан (оставлена только заглушка `/api/dpi/*` и вкладка в UI).

---

## 🛠️ Что исправлено и улучшено

1. **Минимальное потребление ОЗУ и отсутствие Node.js**:
   - Один статический бинарник `aarch64-unknown-linux-musl` со встроенным React-фронтендом (`rust-embed`), нативным `reqwest` и фоновым сканнером утечек RU-доменов (`src/updater_bg.rs`) без второго процесса `updater.js`.
   - Весь интерфейс работает полностью оффлайн без CDN (собственный SVG-график трафика и встроенный редактор YAML).
2. **Исправлен баг отказа/отвала подключения Wi-Fi устройств**:
   - В `config.yaml` в самый верх `rules:` вынесены `DIRECT`-правила для LAN (`192.168.0.0/16`, `169.254.0.0/16`, `255.255.255.255/32`, IPv6 `fe80::/10`, `fc00::/7`), UDP-портов `67/68` (DHCP), `5353` (mDNS), `123` (NTP), `1900` (SSDP), локальных суффиксов (`.lan`, `.local`, `.keenetic.io`, `.keenetic.net`, `my.keenetic.net`) и проверок **Captive Portal** (`captive.apple.com`, `connectivitycheck.gstatic.com`, `connectivitycheck.android.com`, `clients3.google.com`, `www.msftconnecttest.com`, `detectportal.firefox.com` и др.).
   - В `dns:` добавлены `default-nameserver` (bootstrap IP для старта DoH на роутере) и Wi-Fi-безопасный `fake-ip-filter`, которые сохраняются при любом изменении DNS из веб-панели.
   - Убрано автоудаление `GeoIP.dat`/`GeoSite.dat` на старте и убран 2-секундный цикл принудительной перезагрузки ядра (`PUT /configs`).
   - `install.sh` больше **никогда не перезаписывает** существующий `/opt/etc/mihomo/config.yaml`.
3. **Совместимость с Keenetic `aarch64` (XKeen 2.x, Mihomo 1.19.x)**:
   - Запросы к Keenetic через нативный RCI API (`http://127.0.0.1:79/rci/...`) вместо отсутствующей на `aarch64` утилиты `ndmq` и чтение ARP напрямую из `/proc/net/arp`.
   - Автоопределение init-скрипта ядра (`S05xkeen`, `S99xkeen`, `S99mihomo`, `S99clash`).
   - Автоматическое чтение `secret` и `external-controller` из `config.yaml` с передачей `Authorization: Bearer <secret>`.
   - Новая вкладка **«Диагностика и ОС»** (`/api/system/diagnostics`) для проверки правил Wi-Fi, RCI, `secret` и службы XKeen.

---

## 🚀 Быстрая установка на роутер (Keenetic `aarch64`)

Подключитесь по SSH к роутеру и выполните одну команду (Node.js и Rust на роутере **не нужны**, скачивается готовый статический бинарник `dist/mihomo-controller-aarch64`):

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/Niko0197/Mihomo-controller/main/install.sh)"
```

Или скопируйте `dist/mihomo-controller-aarch64`, `install.sh`, `config.yaml`, `clients_rules.yaml` в `/opt/root/mihomo-controller/` и запустите:

```sh
chmod +x /opt/root/mihomo-controller/install.sh
/opt/root/mihomo-controller/install.sh
```

После запуска панель доступна по адресу `http://192.168.1.1:4000`.

---

## 🔨 Самостоятельная сборка из исходников (на ПК)

Требуются Node.js (для сборки React-интерфейса), Rust + `cargo-zigbuild` и Zig:

```powershell
# 1. Сборка React-интерфейса (встраивается внутрь бинарника Rust)
cd frontend
npm install
npm run build

# 2. Юнит-тесты и кросс-компиляция статического бинарника под Keenetic aarch64
cd ..
cargo test
cargo zigbuild --release --target aarch64-unknown-linux-musl
```

Собранный бинарник: `target/aarch64-unknown-linux-musl/release/mihomo-controller` (готовая копия в репозитории: `dist/mihomo-controller-aarch64`).

---

## ⚙️ Пайплайн атомарных изменений и Graphify

Для безопасной разработки на Windows (PowerShell 5.1) настроен атомарный пайплайн [`scripts/ship.ps1`](scripts/ship.ps1) и локальный граф знаний `graphify-out/` (исключён из Git через `.gitignore`):

```powershell
# 1. Быстрая проверка перед коммитом (LF в *.sh, сборка React при изменениях, cargo test, обновление графа)
.\scripts\ship.ps1 -CheckOnly

# 2. Атомарный коммит + сборка статического бинарника под aarch64 (если менялся код) + push на GitHub
.\scripts\ship.ps1 -Message "fix: ..." -Push

# 3. Коммит + push + атомарный деплой на роутер по SSH/SCP с бэкапом и автооткатом при сбое
.\scripts\ship.ps1 -Message "fix: ..." -Push -RouterHost "root@192.168.1.1" -RouterPort 222
```

Git-хуки дополнительно страхуют каждый коммит:
- `.git/hooks/pre-commit` блокирует случайно попавшие артефакты сборки (`target/`, `node_modules/`, `graphify-out/`), проверяет LF в `*.sh` и ELF `EM_AARCH64` заголовок у `dist/mihomo-controller-aarch64`;
- `post-commit` автоматически синхронизирует граф знаний Graphify.
