#!/bin/bash
# setup-fcitx5-theme.sh — DEPRECATED (2026-09-06)
# This installer was absorbed into the Omarchy shell plugin
# glasschan.oma-swiss (OmaSwiss) as the "Fcitx5 candidate theme" panel
# toggle. It themes the fcitx5 candidate window with the Omarchy palette
# (rounded corners, translucent rim, vibrancy blur) and retints on every
# theme change. Do not install from here — two owners of the same files is
# exactly what this deprecation removes.

case "${1:-}" in
    -h|--help)
        echo "Usage: $0 [OPTION]"
        echo ""
        echo "  -i, --install     Deprecated (absorbed into OmaSwiss)"
        echo "  -u, --uninstall   Uninstall via OmaSwiss plugin script"
        echo "  -s, --status      Deprecated"
        echo "  -h, --help        Show this help"
        exit 0
        ;;
esac

echo "setup-fcitx5-theme.sh is deprecated — absorbed into OmaSwiss (glasschan.oma-swiss)." >&2
echo "Use the 'Fcitx5 candidate theme' toggle in the OmaSwiss bar panel instead." >&2
echo "To remove an existing integration (standalone install OR the plugin's)," >&2
echo "  run: sh \"\$HOME/.config/omarchy/plugins/glasschan.oma-swiss/fcitx5-theme.sh\" unapply" >&2
exit 1
