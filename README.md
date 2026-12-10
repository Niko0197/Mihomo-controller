# Mihomo Controller (Rust + React)

Ультра-лёгкая веб-панель управления **Mihomo (Clash Meta)** и **ByeDPI** для роутеров **Keenetic Ultra KN-1812 (`aarch64`, Entware + XKeen)**, переписанная на **Rust (Axum + Tokio)** и **React (TypeScript + Vite)**.

---

## 📊 Оценка нагрузки на роутер (Keenetic Ultra KN-1812)

Ниже приведены расчётные/ориентировочные значения нагрузки для **Keenetic Ultra KN-1812** (MediaTek **MT7988D**, 2× Cortex-A73 @ 1.8 ГГц, **512 МБ ОЗУ**, Entware на USB) по сравнению со старой версией на Node.js v1.x:

| Параметр | Было (Node.js v1.x) | Стало (Rust + React v2.0) |
|---|---|---|
| **ОЗУ контроллера (простой / фон)** | `~35–70 МБ` RSS (`server.js` + `updater.js` + V8) | **`~4–8 МБ` RSS** (один нативный бинарник, 2 потока Tokio) |
| **ОЗУ при открытой панели и стримах** | `~60–110 МБ` RSS (пики V8 GC) | **`~8–14 МБ` RSS** (без GC-пиков) |
| **CPU (MT7988D) в простое / фоне** | `~1–3%` (частые спауны `ndmq`, `ip neigh`, `curl`) | **`< 0.2–0.5%`** (прямое чтение `/proc/*` и локальный HTTP RCI) |
| **CPU при активном UI / Web-стримах** | `~3–8%` | **`~1–3%`** |
| **CPU на пике (бенчмарк 10 пресетов ByeDPI)** | `~15–25%` (серия `curl` через процесс-обёртку) | **`~5–10%`** (нативный `reqwest` SOCKS5 без `curl`) |
| **Место на Entware / USB** | `~60+ МБ` (`node` + `server.js` + `public/`) | **`~3.54 МБ`** (`dist/mihomo-controller-aarch64` со встроенным gzip UI) |
| **Размер веб-интерфейса (Gzip)** | `~550+ КБ` + внешние CDN (CodeMirror, Chart.js) | **`~68 КБ` gzip** полностью оффлайн (без CDN) |
| **Логи панели на диске и в ОЗУ** | До 10 000 строк в ОЗУ + файлы до 10 МБ | Кольцевой буфер **1 000 строк** + ротация файла на **2 МБ** |

### Суммарный бюджет ОЗУ всего стека на KN-1812 (512 МБ RAM)
- **Веб-контроллер (`mihomo-controller`)**: `~4–14 МБ`
- **Ядро Mihomo (`config.yaml` на `.mrs` rule-sets, без тяжёлых `.dat`/`.mmdb`)**: `~35–65 МБ`
- **Две службы ByeDPI (`ciadpi-1` + `ciadpi-2`)**: `~4–8 МБ`
- **Итого весь стек обхода + панель**: **`~45–85 МБ` из 512 МБ** (остаётся `> 400 МБ` для самой KeeneticOS, Wi-Fi и кэша).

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
3. **Совместимость с Keenetic Ultra KN-1812 (`aarch64`, XKeen 2.x, Mihomo 1.19.x)**:
   - Запросы к Keenetic через нативный RCI API (`http://127.0.0.1:79/rci/...`) вместо отсутствующей на `aarch64` утилиты `ndmq` и чтение ARP напрямую из `/proc/net/arp`.
   - Автоопределение init-скрипта ядра (`S05xkeen`, `S99xkeen`, `S99mihomo`, `S99clash`).
   - Автоматическое чтение `secret` и `external-controller` из `config.yaml` с передачей `Authorization: Bearer <secret>`.
   - Новая вкладка **«Диагностика и ОС»** (`/api/system/diagnostics`) для проверки правил Wi-Fi, RCI, `secret` и службы XKeen.

---

## 🚀 Быстрая установка на роутер (Keenetic Ultra KN-1812 `aarch64`)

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
