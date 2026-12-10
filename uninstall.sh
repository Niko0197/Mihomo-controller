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

killall mihomo-controller 2>/dev/null || true

if [ -d "$INSTALL_DIR" ]; then
    rm -rf "$INSTALL_DIR"
    echo "  ✓ Директория $INSTALL_DIR удалена."
fi

echo "  ✓ Mihomo Controller полностью удалён."
