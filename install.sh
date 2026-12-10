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

# 5. Настройка ByeDPI (ciadpi-1 / ciadpi-2) для aarch64 и др. архитектур
echo "→ Шаг 2: Проверка и настройка ByeDPI (слоты 10805 / 10806)..."
OPKG_ARCH=$(opkg print-architecture 2>/dev/null | grep -v 'arch all' | sort -k3 -n | tail -n1 | awk '{print $2}')
UNAME_M=$(uname -m 2>/dev/null)
DPI_ARCH="aarch64"
case "${OPKG_ARCH:-$UNAME_M}" in
    aarch64*|arm64*) DPI_ARCH="aarch64" ;;
    armv7*|armhf*) DPI_ARCH="armv7l" ;;
    mipsel*|mipsle*) DPI_ARCH="mipsel" ;;
    mips*) DPI_ARCH="mips" ;;
    x86_64*|amd64*) DPI_ARCH="x86_64" ;;
esac

if [ ! -f "/opt/bin/ciadpi" ] || ! /opt/bin/ciadpi -h >/dev/null 2>&1; then
    echo "  Скачиваем ByeDPI ($DPI_ARCH)..."
    BYEDPI_URL="https://github.com/hufrea/byedpi/releases/download/v0.17.3/byedpi-17.3-${DPI_ARCH}.tar.gz"
    curl -sSL "$BYEDPI_URL" | tar -xz -C /tmp/ 2>/dev/null || true
    if [ -f "/tmp/ciadpi-${DPI_ARCH}" ]; then
        mv -f "/tmp/ciadpi-${DPI_ARCH}" /opt/bin/ciadpi
    elif [ -f "/tmp/ciadpi" ]; then
        mv -f "/tmp/ciadpi" /opt/bin/ciadpi
    fi
    chmod +x /opt/bin/ciadpi 2>/dev/null || true
fi

if [ -f "/opt/bin/ciadpi" ]; then
    ln -sf /opt/bin/ciadpi /opt/bin/ciadpi-1
    ln -sf /opt/bin/ciadpi /opt/bin/ciadpi-2

    if [ ! -f /opt/etc/init.d/S52ciadpi-1 ]; then
        cat << 'EOF' > /opt/etc/init.d/S52ciadpi-1
#!/bin/sh

ENABLED=yes
PROCS=/opt/bin/ciadpi-1
PREARGS=""
ARGS="-i 127.0.0.1 -p 10805 --split 1+s --disorder 1+s -D --pidfile /opt/var/run/ciadpi-1.pid"
DESC="ciadpi-1 (ByeDPI 1 - TV)"
PATH=/opt/sbin:/opt/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

. /opt/etc/init.d/rc.func
EOF
        chmod +x /opt/etc/init.d/S52ciadpi-1
    fi
    /opt/etc/init.d/S52ciadpi-1 restart 2>/dev/null || true

    if [ ! -f /opt/etc/init.d/S53ciadpi-2 ]; then
        cat << 'EOF' > /opt/etc/init.d/S53ciadpi-2
#!/bin/sh

ENABLED=yes
PROCS=/opt/bin/ciadpi-2
PREARGS=""
ARGS="-i 127.0.0.1 -p 10806 --tlsrec 1 -D --pidfile /opt/var/run/ciadpi-2.pid"
DESC="ciadpi-2 (ByeDPI 2 - Phone/PC)"
PATH=/opt/sbin:/opt/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

. /opt/etc/init.d/rc.func
EOF
        chmod +x /opt/etc/init.d/S53ciadpi-2
    fi
    /opt/etc/init.d/S53ciadpi-2 restart 2>/dev/null || true
fi

# 6. Конфигурация Mihomo: НИКОГДА не перезаписываем существующий рабочий config.yaml!
echo "→ Шаг 3: Проверка конфигурации /opt/etc/mihomo/config.yaml..."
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

ENABLED=yes
PROCS=/opt/root/mihomo-controller/mihomo-controller
ARGS=""
PREARGS="DATA_DIR=/opt/root/mihomo-controller"
DESC="mihomo-controller"
PATH=/opt/sbin:/opt/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

. /opt/etc/init.d/rc.func
EOF
chmod +x "$INIT_SCRIPT"

echo "→ Шаг 5: Запуск Mihomo Controller..."
"$INIT_SCRIPT" restart

ROUTER_IP=$(ip -4 addr show br0 2>/dev/null | grep -o 'inet [0-9.]*' | head -n1 | awk '{print $2}' || true)
[ -z "$ROUTER_IP" ] && ROUTER_IP="192.168.1.1"

echo ""
echo "========================================="
echo "  ✓ Mihomo Controller (Rust) запущен!"
echo "  Панель: http://${ROUTER_IP}:4000"
echo "========================================="
