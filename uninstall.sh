#!/bin/sh

# ============================================
#   Mihomo Controller (Rust) — Удаление
# ============================================

INSTALL_DIR="/opt/root/mihomo-controller"
INIT_SCRIPT="/opt/etc/init.d/S99mihomo-controller"

echo "========================================="
echo "   Удаление Mihomo Controller"
echo "========================================="

if [ -f "$INIT_SCRIPT" ]; then
    "$INIT_SCRIPT" stop 2>/dev/null || true
    rm -f "$INIT_SCRIPT"
    echo "  ✓ Служба $INIT_SCRIPT удалена."
fi

for SVC in /opt/etc/init.d/S52ciadpi-1 /opt/etc/init.d/S53ciadpi-2 /opt/etc/init.d/S52ciadpi-youtube; do
    if [ -f "$SVC" ]; then
        "$SVC" stop 2>/dev/null || true
        rm -f "$SVC"
    fi
done
rm -f /opt/bin/ciadpi /opt/bin/ciadpi-1 /opt/bin/ciadpi-2 /opt/bin/ciadpi-test

killall mihomo-controller ciadpi ciadpi-1 ciadpi-2 2>/dev/null || true

if [ -d "$INSTALL_DIR" ]; then
    rm -rf "$INSTALL_DIR"
    echo "  ✓ Директория $INSTALL_DIR удалена."
fi

echo "  ✓ Mihomo Controller полностью удалён."
