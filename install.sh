#!/bin/sh

# =====================================================================
#   Mihomo Controller (Rust + React) — Установка / Обновление
#   Целевое устройство: Keenetic Ultra KN-1812 (aarch64) + Entware + XKeen
# =====================================================================

GITHUB_USER="Niko0197"
REPO_NAME="Mihomo-controller"
BRANCH="${BRANCH:-main}"
RAW_BASE="https://raw.githubusercontent.com/${GITHUB_USER}/${REPO_NAME}/${BRANCH}"

INSTALL_DIR="/opt/root/mihomo-controller"
INIT_SCRIPT="/opt/etc/init.d/S99mihomo-controller"
BIN_NAME="mihomo-controller"
SCRIPT_DIR="$(cd "$(dirname "$0")" 2>/dev/null && pwd || echo "")"

echo "========================================="
echo "   Установка Mihomo Controller (Rust)"
echo "========================================="

# 1. Проверка Entware
if [ ! -d "/opt" ]; then
    echo "✗ Ошибка: Entware (/opt) не обнаружен!"
    exit 1
fi

# 2. Базовые утилиты (без Node.js!)
echo "→ Шаг 1: Проверка базовых утилит (curl, tar, gzip)..."
for PKG in curl tar gzip; do
    if ! command -v "$PKG" >/dev/null 2>&1; then
        opkg update >/dev/null 2>&1 || true
        opkg install "$PKG" 2>/dev/null || true
    fi
done

# 3. Остановка старой службы при обновлении
if [ -f "$INIT_SCRIPT" ]; then
    echo "→ Останавливаем текущую службу $INIT_SCRIPT..."
    "$INIT_SCRIPT" stop 2>/dev/null || true
    sleep 1
fi
killall "$BIN_NAME" 2>/dev/null || true

# 4. Установка бинарника Rust в $INSTALL_DIR
mkdir -p "$INSTALL_DIR/logs" /opt/etc/mihomo/proxy_providers /opt/etc/mihomo/rules /opt/bin /opt/var/run

SRC_BIN=""
for CAND in \
    "$SCRIPT_DIR/dist/mihomo-controller-aarch64" \
    "$SCRIPT_DIR/target/aarch64-unknown-linux-musl/release/$BIN_NAME" \
    "$SCRIPT_DIR/$BIN_NAME"; do
    if [ -n "$CAND" ] && [ -f "$CAND" ]; then
        SRC_BIN="$CAND"
        break
    fi
done

if [ -n "$SRC_BIN" ]; then
    if [ "$SRC_BIN" != "$INSTALL_DIR/$BIN_NAME" ]; then
        cp -f "$SRC_BIN" "$INSTALL_DIR/$BIN_NAME"
    fi
    chmod +x "$INSTALL_DIR/$BIN_NAME"
    echo "  ✓ Установлен локальный бинарник: $INSTALL_DIR/$BIN_NAME"
else
    echo "→ Локальный бинарник не найден — скачиваем готовый aarch64 бинарник с GitHub ($BRANCH)..."
    if curl -fSL "${RAW_BASE}/dist/mihomo-controller-aarch64" -o "$INSTALL_DIR/${BIN_NAME}.tmp" && [ -s "$INSTALL_DIR/${BIN_NAME}.tmp" ]; then
        mv -f "$INSTALL_DIR/${BIN_NAME}.tmp" "$INSTALL_DIR/$BIN_NAME"
        chmod +x "$INSTALL_DIR/$BIN_NAME"
        echo "  ✓ Скачан и установлен бинарник: $INSTALL_DIR/$BIN_NAME"
    else
        rm -f "$INSTALL_DIR/${BIN_NAME}.tmp"
        echo "✗ Ошибка: не удалось скачать бинарник с ${RAW_BASE}/dist/mihomo-controller-aarch64"
        exit 1
    fi
fi

# Скачиваем/копируем вспомогательные файлы (clients_rules.yaml, uninstall.sh)
if [ -n "$SCRIPT_DIR" ] && [ -f "$SCRIPT_DIR/clients_rules.yaml" ] && [ ! -f "$INSTALL_DIR/clients_rules.yaml" ]; then
    cp -f "$SCRIPT_DIR/clients_rules.yaml" "$INSTALL_DIR/clients_rules.yaml"
elif [ ! -f "$INSTALL_DIR/clients_rules.yaml" ]; then
    curl -fsSL "${RAW_BASE}/clients_rules.yaml" -o "$INSTALL_DIR/clients_rules.yaml" 2>/dev/null || true
fi

if [ -n "$SCRIPT_DIR" ] && [ -f "$SCRIPT_DIR/uninstall.sh" ] && [ "$SCRIPT_DIR" != "$INSTALL_DIR" ]; then
    cp -f "$SCRIPT_DIR/uninstall.sh" "$INSTALL_DIR/uninstall.sh"
    chmod +x "$INSTALL_DIR/uninstall.sh"
elif [ ! -f "$INSTALL_DIR/uninstall.sh" ]; then
    curl -fsSL "${RAW_BASE}/uninstall.sh" -o "$INSTALL_DIR/uninstall.sh" 2>/dev/null && chmod +x "$INSTALL_DIR/uninstall.sh" || true
fi

# 5. Конфигурация Mihomo: НИКОГДА не перезаписываем существующий рабочий config.yaml!
echo "→ Шаг 2: Проверка конфигурации /opt/etc/mihomo/config.yaml..."
if [ ! -f "/opt/etc/mihomo/config.yaml" ]; then
    if [ -n "$SCRIPT_DIR" ] && [ -f "$SCRIPT_DIR/config.yaml" ]; then
        cp -f "$SCRIPT_DIR/config.yaml" /opt/etc/mihomo/config.yaml
        chmod 644 /opt/etc/mihomo/config.yaml
        echo "  ✓ Развернут базовый Wi-Fi-безопасный config.yaml"
    else
        curl -fsSL "${RAW_BASE}/config.yaml" -o /opt/etc/mihomo/config.yaml 2>/dev/null && chmod 644 /opt/etc/mihomo/config.yaml && echo "  ✓ Скачан и развернут базовый Wi-Fi-безопасный config.yaml" || true
    fi
else
    echo "  • Существующий /opt/etc/mihomo/config.yaml сохранён без изменений."
fi

if [ ! -f "/opt/etc/mihomo/clients_rules.yaml" ] && [ -f "$INSTALL_DIR/clients_rules.yaml" ]; then
    cp -f "$INSTALL_DIR/clients_rules.yaml" /opt/etc/mihomo/clients_rules.yaml
    chmod 644 /opt/etc/mihomo/clients_rules.yaml
fi

# 7. Автоопределение службы XKeen / Mihomo (S05xkeen / S99xkeen / S99mihomo)
XKEEN_SVC=""
for SVC in /opt/etc/init.d/S05xkeen /opt/etc/init.d/S99xkeen /opt/etc/init.d/S99mihomo /opt/etc/init.d/S99clash; do
    if [ -f "$SVC" ]; then
        XKEEN_SVC="$SVC"
        break
    fi
done
if [ -n "$XKEEN_SVC" ]; then
    echo "  ✓ Обнаружена служба ядра: $XKEEN_SVC"
fi

# 8. Создание init-скрипта контроллера (без Node.js!)
echo "→ Шаг 4: Настройка автозапуска $INIT_SCRIPT..."
cat << 'EOF' > "$INIT_SCRIPT"
#!/bin/sh

export DATA_DIR=/opt/root/mihomo-controller

ENABLED=yes
PROCS=/opt/root/mihomo-controller/mihomo-controller
ARGS=""
PREARGS=""
DESC="mihomo-controller"
PATH=/opt/sbin:/opt/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

. /opt/etc/init.d/rc.func
EOF
chmod +x "$INIT_SCRIPT"

echo "→ Шаг 5: Запуск Mihomo Controller..."
"$INIT_SCRIPT" restart
sleep 1

ROUTER_IP=$(ip -4 addr show br0 2>/dev/null | grep -o 'inet [0-9.]*' | head -n1 | awk '{print $2}' || true)
[ -z "$ROUTER_IP" ] && ROUTER_IP="192.168.1.1"

echo ""
echo "========================================="
if pidof "$BIN_NAME" >/dev/null 2>&1; then
    echo "  ✓ Mihomo Controller (Rust) запущен!"
    echo "  Панель: http://${ROUTER_IP}:4000"
else
    echo "  ✗ Ошибка: $BIN_NAME не запустился!"
    echo "  Попробуйте запустить вручную для просмотра ошибки:"
    echo "  DATA_DIR=$INSTALL_DIR $INSTALL_DIR/$BIN_NAME"
    if [ -f "$INSTALL_DIR/logs/panel.log" ]; then
        echo "  --- Последние строки logs/panel.log ---"
        tail -n 15 "$INSTALL_DIR/logs/panel.log"
    fi
fi
echo "========================================="
