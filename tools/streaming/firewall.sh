#!/bin/sh
# Sunshine ports on soucouyant: LAN and WireGuard only (replaces the open-to-all rules).
# Run once as root: sudo sh tools/streaming/firewall.sh
# Allowed sources (CIDRs, separated by spaces or lines): SUNSHINE_ALLOW_FROM, else the file
# ~/.config/sunshine/allow-from of the user who runs sudo. Name the home LAN and wg-easy's
# client subnet. Re-run after changing either network.
# TCP 47984 47989 48010, UDP 47998-48000 48002 48010. The web UI (47990) stays
# closed: sunshine.conf allows it from this PC only.
USER_HOME=$(getent passwd "${SUDO_USER:-$(id -un)}" | cut -d: -f6)
ALLOW_FILE=$USER_HOME/.config/sunshine/allow-from
ALLOW_FROM=${SUNSHINE_ALLOW_FROM:-$(cat "$ALLOW_FILE" 2>/dev/null)}
# Stop before any rule is removed: without a source the stream would be closed to everyone.
case $ALLOW_FROM in
*[0-9]*) ;;
*)
    echo "error: no allowed networks: set SUNSHINE_ALLOW_FROM or write them to $ALLOW_FILE" >&2
    exit 1
    ;;
esac
for p in 47984 47989 47990 47998 47999 48000 48010; do ufw delete allow "$p"; done
for p in 47998 47999 48000 48010; do ufw delete allow "$p/udp"; done
for src in $ALLOW_FROM; do
    ufw allow from "$src" to any port 47984,47989,48010 proto tcp comment Sunshine
    ufw allow from "$src" to any port 47998:48000,48002,48010 proto udp comment Sunshine
done
ufw status | grep -E 'Sunshine|479|480'
